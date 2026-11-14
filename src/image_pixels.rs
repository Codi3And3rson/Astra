//! Bounded PNG validation and deterministic mask compositing in the owner broker.
use super::*;
struct Pixels {w:u32,h:u32,rgba:Vec<u8>}
fn decode(bytes:&[u8])->Result<Pixels>{
    ensure!(bytes.len()<=16*1024*1024,"PNG exceeds the 16 MiB image limit");
    let mut decoder=png::Decoder::new(std::io::Cursor::new(bytes));decoder.set_limits(png::Limits{bytes:128*1024*1024});
    decoder.set_transformations(png::Transformations::EXPAND|png::Transformations::STRIP_16);
    let mut reader=decoder.read_info()?;let (w,h)=(reader.info().width,reader.info().height);
    ensure!(w>0&&h>0&&w<=4096&&h<=4096,"PNG dimensions exceed the image limit");
    let n=reader.output_buffer_size().context("PNG buffer overflow")?;ensure!(n<=64*1024*1024,"PNG decoded buffer exceeds limit");
    let mut data=vec![0u8;n];let info=reader.next_frame(&mut data)?;data.truncate(info.buffer_size());
    let channels=info.color_type.samples();let mut rgba=Vec::with_capacity(w as usize*h as usize*4);
    for p in data.chunks_exact(channels){rgba.extend_from_slice(&match info.color_type {
        png::ColorType::Rgb=>[p[0],p[1],p[2],255],png::ColorType::Rgba=>[p[0],p[1],p[2],p[3]],
        png::ColorType::Grayscale=>[p[0],p[0],p[0],255],png::ColorType::GrayscaleAlpha=>[p[0],p[0],p[0],p[1]],
        _=>bail!("PNG color format could not be normalized")
    });}
    ensure!(rgba.len()==w as usize*h as usize*4,"Incomplete PNG pixels");Ok(Pixels{w,h,rgba})
}
fn read(path:&Path)->Result<Pixels>{ensure!(fs::metadata(path)?.len()<=16*1024*1024,"Image file exceeds limit");decode(&fs::read(path)?)}
pub fn validate_bytes(bytes:&[u8])->Result<(u32,u32)>{let p=decode(bytes)?;Ok((p.w,p.h))}
pub fn validate(path:&Path,w:u32,h:u32)->Result<()>{let p=read(path)?;ensure!(p.w==w&&p.h==h,"Image backend returned unexpected dimensions");Ok(())}
fn sample(p:&Pixels,x:u32,y:u32,w:u32,h:u32)->[u8;4]{
    // Center crop and bilinear resize, matching the documented reference geometry.
    let scale=(p.w as f64/w as f64).min(p.h as f64/h as f64);
    let sx=((x as f64+0.5)*scale+(p.w as f64-w as f64*scale)/2.-0.5).clamp(0.,p.w as f64-1.);
    let sy=((y as f64+0.5)*scale+(p.h as f64-h as f64*scale)/2.-0.5).clamp(0.,p.h as f64-1.);
    let x0=sx.floor() as u32;let y0=sy.floor() as u32;let x1=(x0+1).min(p.w-1);let y1=(y0+1).min(p.h-1);let fx=sx-x0 as f64;let fy=sy-y0 as f64;
    let at=|xx:u32,yy:u32,c:usize|p.rgba[((yy*p.w+xx)*4) as usize+c] as f64;
    std::array::from_fn(|c|((at(x0,y0,c)*(1.-fx)+at(x1,y0,c)*fx)*(1.-fy)+(at(x0,y1,c)*(1.-fx)+at(x1,y1,c)*fx)*fy).round() as u8)
}
fn composite(original:&Pixels,generated:&mut Pixels,mask:&Pixels){
    for y in 0..generated.h{for x in 0..generated.w{
        let old=sample(original,x,y,generated.w,generated.h);let m=sample(mask,x,y,generated.w,generated.h);
        let weight=((m[0] as u32+m[1] as u32+m[2] as u32)/3)*m[3] as u32/255;let i=((y*generated.w+x)*4) as usize;
        for c in 0..4{generated.rgba[i+c]=((old[c] as u32*(255-weight)+generated.rgba[i+c] as u32*weight+127)/255) as u8;}
    }}
}
pub fn composite_mask(original:&Path,output:&Path,mask:&Path)->Result<()>{
    let original=read(original)?;let mut generated=read(output)?;let mask=read(mask)?;composite(&original,&mut generated,&mask);
    let mut file=File::create(output)?;{
        let mut encoder=png::Encoder::new(&mut file,generated.w,generated.h);encoder.set_color(png::ColorType::Rgba);encoder.set_depth(png::BitDepth::Eight);
        let mut writer=encoder.write_header()?;writer.write_image_data(&generated.rgba)?;writer.finish()?;
    }file.sync_all()?;Ok(())
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn a_mask_preserves_unselected_rgba_exactly(){
        let old=Pixels{w:2,h:1,rgba:vec![10,20,30,255,91,82,73,29]};let mut out=Pixels{w:2,h:1,rgba:vec![200,180,160,255,255,255,255,255]};
        let mask=Pixels{w:2,h:1,rgba:vec![255,255,255,255,0,0,0,255]};composite(&old,&mut out,&mask);
        assert_eq!(&out.rgba[..4],&[200,180,160,255]);assert_eq!(&out.rgba[4..],&old.rgba[4..]);
    }
    #[test]fn feathering_blends_and_corrupt_png_is_rejected(){
        let old=Pixels{w:1,h:1,rgba:vec![0,0,0,255]};let mut out=Pixels{w:1,h:1,rgba:vec![200,200,200,255]};let mask=Pixels{w:1,h:1,rgba:vec![128,128,128,255]};
        composite(&old,&mut out,&mask);assert_eq!(out.rgba,[100,100,100,255]);assert!(validate_bytes(b"\x89PNG\r\n\x1a\ncorrupt").is_err());
    }
}
