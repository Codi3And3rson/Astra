"""Offline, lossless ControlNet layout adapter regression; no model weights needed."""
import json,struct,sys,time
from pathlib import Path
P=Path(__file__).resolve().parents[1];sys.path.insert(0,str(P/'tools'))
import controlnet_layout as c
root=P/'.checkpoints'/('controlnet-layout-'+str(time.time_ns()));root.mkdir(parents=True)
header={'conv_in.weight':{'dtype':'F16','shape':[320,4,3,3],'data_offsets':[0,23040]},'controlnet_down_blocks.0.bias':{'dtype':'F16','shape':[320],'data_offsets':[23040,23680]}}
encoded=json.dumps(header).encode();encoded+=b' '*((-len(encoded))%8);payload=bytes(range(256))*(23680//256)+bytes(range(23680%256));source=root/'source.safetensors';source.write_bytes(struct.pack('<Q',len(encoded))+encoded+payload)
target=root/'converted.safetensors';r=c.convert(source,target)
with target.open('rb') as f:
 n=struct.unpack('<Q',f.read(8))[0];converted=json.loads(f.read(n));assert f.read()==payload
assert converted['input_blocks.0.0.weight']==header['conv_in.weight'];assert converted['zero_convs.0.0.bias']==header['controlnet_down_blocks.0.bias'];assert r['tensor_count']==2
assert c.name('down_blocks.1.downsamplers.0.conv.weight')=='input_blocks.6.0.op.weight'
assert c.name('down_blocks.2.resnets.1.conv_shortcut.weight')=='input_blocks.8.0.skip_connection.weight'
assert c.name('mid_block.resnets.1.norm2.bias')=='middle_block.2.out_layers.0.bias'
try:c.name('unsupported.weight');raise AssertionError('Unknown tensor accepted')
except ValueError:pass
print('PASS: safe tensor-name conversion, exact payload preservation, original ControlNet block mapping, unknown tensor rejection')
