const read=(key,fallback)=>{try{return JSON.parse(localStorage.getItem(key))??fallback;}catch{return fallback;}};
export const prefs=read('adaptive.preferences',{theme:'graphite',scale:'100',motion:true,contrast:false,notifications:true,pins:[]});
export const sessions=read('adaptive.sessions',{});
export function savePrefs(){localStorage.setItem('adaptive.preferences',JSON.stringify(prefs));applyPrefs();}
export function saveSession(id,prompt){sessions[id]={prompt,created:Date.now()};localStorage.setItem('adaptive.sessions',JSON.stringify(sessions));}
export function applyPrefs(){document.documentElement.dataset.theme=prefs.theme;document.documentElement.dataset.motion=prefs.motion?'on':'off';document.documentElement.dataset.contrast=prefs.contrast?'high':'normal';document.documentElement.style.setProperty('--scale',Number(prefs.scale)/100);}
export const state={view:'command',data:null,error:'',busy:false,started:0,selected:null,draft:'',attachment:null,query:'',toolFilter:'All',memoryQuery:'',demo:false,search:'',loading:true};
export async function invoke(command,args={}){if(!window.__TAURI__?.core?.invoke)throw new Error('Open the Adaptive desktop application to connect to the runtime.');return window.__TAURI__.core.invoke(command,args);}
