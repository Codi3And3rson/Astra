//! Approved Windows BLE GATT adapter and explicit simulator. LAN uses the HTTP adapter.
use super::*;
use serde_json::{Value,json};
use windows::{core::{GUID},Devices::{Bluetooth::{BluetoothLEDevice,BluetoothCacheMode,GenericAttributeProfile::GattCommunicationStatus},Enumeration::DeviceInformation},Storage::Streams::{DataReader,DataWriter},Win32::System::WinRT::{RoInitialize,RO_INIT_MULTITHREADED}};
#[derive(Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub device:String,
    #[serde(default)] pub address:u64,
    #[serde(default)] pub service:String,
    #[serde(default)] pub characteristic:String,
    #[serde(default)] pub allow_write:bool,
    #[serde(default)] pub simulator:bool,
    #[serde(default)] pub remove:bool,
    #[serde(default)] pub value:Vec<u8>,
}
pub fn validate(action:&str,content:&str)->Result<()> {
    let r:Request=serde_json::from_str(content)?;id_ok(&r.device)?;
    ensure!(r.value.len()<=128,"GATT payload limit");
    if action=="device_register" {ensure!(r.address>0&&r.address<1<<48,"48-bit device address required");GUID::try_from(r.service.as_str())?;GUID::try_from(r.characteristic.as_str())?;}
    Ok(())
}
pub fn schema(db:&Connection)->Result<()> {db.execute_batch("CREATE TABLE IF NOT EXISTS devices(id TEXT PRIMARY KEY,definition TEXT NOT NULL,active INTEGER NOT NULL,value BLOB NOT NULL,status TEXT NOT NULL);")?;Ok(())}
pub fn list(rt:&Runtime)->Result<Value>{Ok(json!(rt.db.prepare("SELECT id,definition,active,status FROM devices")?.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"definition":r.get::<_,String>(1)?,"active":r.get::<_,bool>(2)?,"status":r.get::<_,String>(3)?})))?.collect::<std::result::Result<Vec<_>,_>>()?))}
macro_rules! wait {
    ($operation:expr) => {{
        let operation=$operation?;let started=std::time::Instant::now();
        while operation.Status()? == windows_future::AsyncStatus::Started {
            if started.elapsed().as_secs()>=15 {let _=operation.Cancel();bail!("Windows BLE operation timed out");}
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        operation.GetResults()?
    }};
}
pub fn execute(rt:&mut Runtime,task:&Task)->Result<Task>{
    let result=operation(rt,task);
    match result {Ok(v)=>rt.finish(&task.proposal.id,"completed",json!({"result":v,"request_digest":task.digest,"observed_at":now()}))?,Err(e)=>{
        if matches!(task.proposal.action.as_str(),"device_inspect"|"device_pair"|"device_query"|"device_command") {
            let request:Request=serde_json::from_str(&task.proposal.content)?;
            rt.db.execute("UPDATE devices SET status='error' WHERE id=?1 AND active=1",[request.device])?;
        }
        rt.finish(&task.proposal.id,"failed",json!({"error":e.to_string(),"automatic_retry":false}))?;return Err(e);}}
    rt.task(&task.proposal.id)
}
fn operation(rt:&Runtime,task:&Task)->Result<Value>{
    let action=task.proposal.action.as_str();let r:Request=serde_json::from_str(&task.proposal.content)?;
    if action=="device_register" {
        rt.db.execute("INSERT INTO devices VALUES(?1,?2,1,?3,'registered')",params![r.device,task.proposal.content,vec![42u8]])?;
        return Ok(json!({"registered":r.device,"adapter":if r.simulator{"BLE protocol simulator"}else{"Windows BLE GATT"},"physical_verified":false}));
    }
    if action=="device_revoke" {
        ensure!(rt.db.execute("UPDATE devices SET active=0,status='revoked' WHERE id=?1",[&r.device])?==1,"unknown device");
        if r.remove {rt.db.execute("DELETE FROM devices WHERE id=?1 AND active=0",[&r.device])?;}
        return Ok(json!({"revoked":true,"removed":r.remove,"audit_history_preserved":true}));
    }
    if action=="device_discover" {
        unsafe{RoInitialize(RO_INIT_MULTITHREADED)?;}
        let selector=BluetoothLEDevice::GetDeviceSelector()?;
        let found=wait!(DeviceInformation::FindAllAsyncAqsFilter(&selector));let mut devices=Vec::new();
        for i in 0..found.Size()?.min(32) {let d=found.GetAt(i)?;devices.push(json!({"id":d.Id()?.to_string(),"name":d.Name()?.to_string(),"paired":d.Pairing()?.IsPaired()?}));}
        return Ok(json!({"devices":devices,"scope":"Windows BLE enumeration; no automatic registration"}));
    }
    let raw:String=rt.db.query_row("SELECT definition FROM devices WHERE id=?1 AND active=1",[&r.device],|r|r.get(0)).context("device not registered or revoked")?;
    let registered:Request=serde_json::from_str(&raw)?;
    if action=="device_command" {ensure!(registered.allow_write,"device write permission denied");}
    if registered.simulator {
        if action=="device_command" {rt.db.execute("UPDATE devices SET value=?2,status='simulated' WHERE id=?1",params![r.device,r.value])?;}
        let bytes:Vec<u8>=rt.db.query_row("SELECT value FROM devices WHERE id=?1",[&r.device],|r|r.get(0))?;
        return Ok(json!({"value":bytes,"simulator":true,"physical_verified":false,"service":registered.service,"characteristic":registered.characteristic}));
    }
    unsafe{RoInitialize(RO_INIT_MULTITHREADED)?;}
    let device=wait!(BluetoothLEDevice::FromBluetoothAddressAsync(registered.address));
    if action=="device_pair" {
        let info=DeviceInformation::CreateFromIdAsync(&device.DeviceId()?)?;
        let info=wait!(Ok::<_,windows::core::Error>(info));
        let result=wait!(info.Pairing()?.PairAsync());
        return Ok(json!({"pairing_status":format!("{:?}",result.Status()?)}));
    }
    if action=="device_inspect" {
        let result=wait!(device.GetGattServicesWithCacheModeAsync(BluetoothCacheMode::Uncached));
        let status=format!("{:?}",result.Status()?);
        ensure!(result.Status()?==GattCommunicationStatus::Success,"BLE service discovery returned {status}");
        let services=result.Services()?;let mut capabilities=Vec::new();
        for i in 0..services.Size()?.min(32) {
            let service=services.GetAt(i)?;let found=wait!(service.GetCharacteristicsWithCacheModeAsync(BluetoothCacheMode::Uncached));
            let mut characteristics=Vec::new();
            if found.Status()?==GattCommunicationStatus::Success {
                let chars=found.Characteristics()?;
                for j in 0..chars.Size()?.min(64) {
                    let ch=chars.GetAt(j)?;let uuid=format!("{:?}",ch.Uuid()?);
                    characteristics.push(json!({"uuid":uuid,"properties":format!("{:?}",ch.CharacteristicProperties()?)}));
                }
            }
            capabilities.push(json!({"uuid":format!("{:?}",service.Uuid()?),"status":format!("{:?}",found.Status()?),"characteristics":characteristics}));service.Close()?;
        }
        let name=device.Name()?.to_string();device.Close()?;
        rt.db.execute("UPDATE devices SET status='connected' WHERE id=?1",[&r.device])?;
        return Ok(json!({"name":name,"services":capabilities,"simulator":false,"operation":"read-only physical GATT service discovery"}));
    }
    let services=wait!(device.GetGattServicesForUuidWithCacheModeAsync(GUID::try_from(registered.service.as_str())?,BluetoothCacheMode::Uncached));
    ensure!(services.Status()?==GattCommunicationStatus::Success,"BLE service unavailable: {:?}",services.Status()?);
    let service=services.Services()?.GetAt(0)?;
    let chars=wait!(service.GetCharacteristicsForUuidWithCacheModeAsync(GUID::try_from(registered.characteristic.as_str())?,BluetoothCacheMode::Uncached));
    ensure!(chars.Status()?==GattCommunicationStatus::Success,"GATT characteristic unavailable");
    let characteristic=chars.Characteristics()?.GetAt(0)?;
    let value=if action=="device_command" {
        let writer=DataWriter::new()?;writer.WriteBytes(&r.value)?;
        let result=wait!(characteristic.WriteValueAsync(&writer.DetachBuffer()?));ensure!(result==GattCommunicationStatus::Success,"GATT write failed");r.value
    }else{
        let result=wait!(characteristic.ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached));ensure!(result.Status()?==GattCommunicationStatus::Success,"GATT read failed");
        let buffer=result.Value()?;ensure!(buffer.Length()?<=128,"GATT read limit exceeded");let reader=DataReader::FromBuffer(&buffer)?;
        let mut bytes=vec![0;buffer.Length()? as usize];reader.ReadBytes(&mut bytes)?;bytes
    };
    let name=device.Name()?.to_string();service.Close()?;device.Close()?;
    rt.db.execute("UPDATE devices SET status='connected' WHERE id=?1",[&r.device])?;
    Ok(json!({"name":name,"value":value,"simulator":false}))
}

