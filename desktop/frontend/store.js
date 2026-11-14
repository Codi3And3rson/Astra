const read=(key,fallback)=>{try{return JSON.parse(localStorage.getItem(key))??fallback;}catch{return fallback;}};
export const prefs=read('astra.usability.v3.preferences',{theme:'graphite',scale:'100',motion:true,contrast:false,notifications:true,pins:[]});
export const sessions=read('astra.usability.v3.sessions',{});
export function savePrefs(){localStorage.setItem('astra.usability.v3.preferences',JSON.stringify(prefs));applyPrefs();}
export function saveSession(id,prompt){sessions[id]={prompt,created:Date.now()};localStorage.setItem('astra.usability.v3.sessions',JSON.stringify(sessions));}
export function applyPrefs(){document.documentElement.dataset.sidebar=prefs.sidebarHidden?'hidden':'visible';document.documentElement.dataset.theme=prefs.theme;document.documentElement.dataset.motion=prefs.motion?'on':'off';document.documentElement.dataset.contrast=prefs.contrast?'high':'normal';document.documentElement.style.setProperty('--scale',Number(prefs.scale)/100);}
export const state={view:'tools',data:null,error:'',busy:false,started:0,selected:null,draft:'',attachment:null,query:'',toolFilter:'All',memoryQuery:'',demo:false,search:'',loading:true};
export async function invoke(command,args={}){if(!window.__TAURI__?.core?.invoke)throw new Error('Open the Adaptive desktop application to connect to the runtime.');return window.__TAURI__.core.invoke(command,args);}

export function removeSession(id){if(!Object.hasOwn(sessions,id))return;delete sessions[id];localStorage.setItem('astra.usability.v3.sessions',JSON.stringify(sessions));}
