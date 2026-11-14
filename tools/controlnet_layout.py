"""Lossless SD 1.5 ControlNet tensor-name conversion; no pickle or ML runtime.

Mappings follow the original ControlNet blocks used by stable-diffusion.cpp and
the inverse of the Diffusers SD 1.5 checkpoint mapping. Tensor bytes never change.
"""
import hashlib,json,re,shutil,struct
from pathlib import Path

VERSION='sd15-controlnet-names-v1'
def name(key):
    direct={'conv_in':'input_blocks.0.0','time_embedding.linear_1':'time_embed.0','time_embedding.linear_2':'time_embed.2','controlnet_cond_embedding.conv_in':'input_hint_block.0','controlnet_cond_embedding.conv_out':'input_hint_block.14','controlnet_mid_block':'middle_block_out.0'}
    for a,b in direct.items():
        if key.startswith(a+'.'):return b+key[len(a):]
    m=re.fullmatch(r'controlnet_cond_embedding.blocks.(\d+).(weight|bias)',key)
    if m:return f'input_hint_block.{2+2*int(m[1])}.{m[2]}'
    m=re.fullmatch(r'controlnet_down_blocks.(\d+).(weight|bias)',key)
    if m:return f'zero_convs.{m[1]}.0.{m[2]}'
    m=re.fullmatch(r'down_blocks.(\d+).downsamplers.0.conv.(weight|bias)',key)
    if m:return f'input_blocks.{3*(int(m[1])+1)}.0.op.{m[2]}'
    m=re.fullmatch(r'down_blocks.(\d+).attentions.(\d+).(.+)',key)
    if m:return f'input_blocks.{3*int(m[1])+int(m[2])+1}.1.{m[3]}'
    m=re.fullmatch(r'mid_block.attentions.0.(.+)',key)
    if m:return 'middle_block.1.'+m[1]
    m=re.fullmatch(r'down_blocks.(\d+).resnets.(\d+).(.+)',key)
    if m:prefix=f'input_blocks.{3*int(m[1])+int(m[2])+1}.0';rest=m[3]
    else:
        m=re.fullmatch(r'mid_block.resnets.(\d+).(.+)',key)
        if not m:raise ValueError('Unrecognized ControlNet tensor: '+key)
        prefix=f'middle_block.{2*int(m[1])}';rest=m[2]
    mapping={'norm1':'in_layers.0','conv1':'in_layers.2','time_emb_proj':'emb_layers.1','norm2':'out_layers.0','conv2':'out_layers.3','conv_shortcut':'skip_connection'}
    first,field=rest.rsplit('.',1)
    if first not in mapping or field not in ('weight','bias'):raise ValueError('Unrecognized residual tensor: '+key)
    return prefix+'.'+mapping[first]+'.'+field

def digest(path):
    with Path(path).open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def convert(source,target):
    source=Path(source);target=Path(target)
    with source.open('rb') as f:
        n=struct.unpack('<Q',f.read(8))[0]
        if n>16*1024*1024:raise ValueError('ControlNet header exceeds limit')
        header=json.loads(f.read(n))
        if header.get('conv_in.weight',{}).get('shape')!=[320,4,3,3]:raise ValueError('Expected a Diffusers SD 1.5 ControlNet')
        converted={}
        for key,value in header.items():
            if key=='__metadata__':continue
            mapped=name(key)
            if mapped in converted:raise ValueError('Duplicate converted tensor')
            converted[mapped]=value
        converted['__metadata__']={**header.get('__metadata__',{}),'astra_conversion':VERSION}
        encoded=json.dumps(converted,separators=(',',':'),sort_keys=True).encode();encoded+=b' '*((-len(encoded))%8)
        partial=target.with_suffix('.partial')
        with partial.open('wb') as output:output.write(struct.pack('<Q',len(encoded)));output.write(encoded);shutil.copyfileobj(f,output,1024*1024)
    partial.replace(target)
    result=dict(conversion=VERSION,source=str(source),source_sha256=digest(source),output=str(target),output_sha256=digest(target),tensor_count=len(converted)-1,tensor_bytes_unchanged=True)
    target.with_suffix('.provenance.json').write_text(json.dumps(result,indent=2),encoding='utf-8');return result
