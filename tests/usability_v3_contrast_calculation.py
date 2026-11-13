import json,re
from pathlib import Path
r=json.load(open('evidence/usability-v3-contrast-detail.json'))
def color(s):
 nums=[float(v) for v in re.findall(r'[\d.]+',s)];return nums[:3],nums[3] if len(nums)>3 else 1
def over(s,b):
 c,a=color(s);return [c[i]*a+b[i]*(1-a) for i in range(3)]
def lum(c):
 def f(v):
  v=v/255;return v/12.92 if v<=.04045 else ((v+.055)/1.055)**2.4
 return sum(f(v)*w for v,w in zip(c,[.2126,.7152,.0722]))
rows=[]
for check in r['checks']:
 for n in check.get('contrastSamples',[]):
  bg=[255,255,255];supported=True
  for layer in reversed(n['chain']):
   supported &= layer['opacity']=='1';bg=over(layer['background'],bg)
   image=layer['image']
   if image!='none':
    stops=re.findall(r'rgba?\([^)]*\)',image);supported &= bool(stops) and 'url(' not in image
    if stops:bg=[max(c[i] for c in [over(x,bg) for x in stops]) for i in range(3)]
  fg=over(n['placeholder'] or n['chain'][0]['color'],bg);supported &= all(fg[i]>=bg[i] for i in range(3))
  ratio=(lum(fg)+.05)/(lum(bg)+.05)
  rows.append({'view':check['name'],'target':n['target'],'reason':n['reason'],'conservative_ratio':round(ratio,3),'supported':supported,'meets_4_5':supported and ratio>=4.5,'visibility_verified':False if n['reason']=='elmPartiallyObscured' else None})
report={'classification':'Computed-style contrast analysis, not physical display or screen-reader acceptance','method':'Composite ancestor colors and gradient stops; use per-channel maximum background as conservative bound for light text, opacity 1 only. Placeholder color used when field empty. Threshold 4.5 for every sample, including logo. Does not resolve occlusion.','samples':rows,'all_supported_samples_meet_4_5':all(x['meets_4_5'] for x in rows),'minimum_ratio':min(x['conservative_ratio'] for x in rows)}
Path('evidence/usability-v3-contrast-calculation.json').write_text(json.dumps(report,indent=2));print(len(rows),'samples; minimum ratio',report['minimum_ratio'],'all pass',report['all_supported_samples_meet_4_5']);print([x for x in rows if not x['meets_4_5']])
