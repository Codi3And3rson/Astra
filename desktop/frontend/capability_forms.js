// Labels describe the authority being requested. Values are validated again by the broker.
const text=(key,label,value='')=>({key,label,value,type:'text'});
const area=(key,label,value='')=>({key,label,value,type:'textarea'});
const number=(key,label,value)=>({key,label,value,type:'number'});
const check=(key,label,value=false)=>({key,label,value,type:'checkbox'});
const json=(key,label,value)=>({key,label,value:JSON.stringify(value,null,2),type:'json'});
const project=()=>text('project','Project ID');
const endpoint=()=>text('endpoint','Registered connection ID');
const device=()=>text('device','Device ID');
export const forms={
 intelligence:['Use an offline specialist',[text('operation','Operation: math, graph, data, code, document, search, memory_index or memory_search','math'),project(),text('path','Project file (for code, documents or datasets)'),text('query','Search question'),json('data','Operation arguments',{expression:'x**2',operation:'differentiate',variable:'x'})]],
 terminal:['Run a restricted command',[text('shell','Shell: powershell or cmd','powershell'),area('command','Exact command',"Write-Output 'Hello from Astra'"),text('directory','Approved working directory','C:\\Windows'),number('timeout_seconds','Timeout in seconds',10)]],
 project_register:['Connect a project',[project(),text('path','Absolute project folder')]],
 project_index:['Refresh project index',[project()]],
 project_read:['Read a project file',[project(),text('path','File path within project')]],
 project_search:['Search the index',[project(),text('query','Search text')]],
 project_edit:['Propose a file replacement',[project(),text('path','File path within project'),text('expected_sha256','Current file SHA-256 from Read file'),area('replacement','Complete replacement text (small files)')]],
 project_revoke:['Disconnect project',[project()]],
 routine_save:['Save or update a routine',[text('id','Routine ID'),number('first_run','First execution (Unix seconds)',Math.floor(Date.now()/1000)+60),number('interval_seconds','Repeat every seconds; 0 for once',3600),text('event','Optional explicit event name'),check('authorize_reads','Allow these exact project reads without further prompts'),number('max_read_retries','Read-only retry limit (0-3)',0),json('steps','Workflow steps; consequential actions still require approval',[{action:'create_note',content:'Review this scheduled note before saving.'}])]],
 workflow_plan:['Create an ordered workflow',[json('steps','Ordered action proposals',[{action:'create_note',content:'First step'},{action:'create_note',content:'Second step'}])]],
 research_fetch:['Retrieve sources',[json('urls','Public source URLs',['https://example.com'])]],
 research_search:['Search with an approved Wikipedia-compatible provider',[endpoint(),text('path','Permitted search API path','/w/api.php'),text('query','Search topic')]],
 endpoint_register:['Register a scoped connection',[text('id','Connection ID'),text('kind','Adapter: local, lan_device, integration, search','local'),text('base_url','Exact server origin','http://127.0.0.1:8000'),json('operations','Allowed HTTP methods and exact paths',[{method:'GET',path:'/status'}]),check('authenticated','Require a bearer token (HTTPS only)'),text('ca_sha256','Optional CA SHA-256 (DER; authorized Pi HTTPS endpoint only)')]],
 endpoint_call:['Invoke an approved operation',[endpoint(),text('method','HTTP method','GET'),text('path','Exact permitted path','/status'),area('body','Optional JSON request body')]],
 endpoint_revoke:['Disconnect and erase stored credential',[endpoint()]],
 lan_discover:['Query explicitly approved local device URLs',[json('urls','Exact discovery URLs; no subnet scans',['http://127.0.0.1:8000/capabilities'])]],
 device_inspect:['Inspect physical GATT services (read-only)',[device()]],
 device_discover:['Discover Windows BLE devices',[text('device','Discovery record label','discovery')]],
 device_register:['Register a BLE characteristic',[device(),number('address','Bluetooth address as decimal',123456),text('service','GATT service UUID','0000180f-0000-1000-8000-00805f9b34fb'),text('characteristic','GATT characteristic UUID','00002a19-0000-1000-8000-00805f9b34fb'),check('allow_write','Permit separately approved writes'),check('simulator','Developer test only: simulate a device instead of using hardware',false)]],
 device_pair:['Request Windows pairing',[device()]],
 device_query:['Read registered GATT characteristic',[device()]],
 device_command:['Write registered GATT characteristic',[device(),json('value','Approved bytes (0-255)',[1])]],
 device_revoke:['Revoke BLE access',[device(),check('remove','Also remove connection configuration; preserve audit history')]],
};
export const capabilityIds={'Offline intelligence':'intelligence','Restricted terminal':'terminal','Project intelligence':'projects','Durable routines':'routines','Research browser':'research','Local services':'services','Device network':'devices','External integrations':'integrations','Local notes':'notes'};
