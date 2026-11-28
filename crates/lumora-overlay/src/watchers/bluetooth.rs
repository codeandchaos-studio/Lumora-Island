use std::collections::HashMap;
use std::time::{Duration, Instant};

use windows::core::Interface;
use windows::Devices::Enumeration::DeviceInformation;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize};

use crate::state::GLOBAL_STATE;
use crate::watchers::should_stop;

pub fn spawn() {
    std::thread::spawn(bluetooth_loop);
}

fn bluetooth_loop() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }

    // Query paired & connected Bluetooth classic + BLE devices cleanly via AQS
    let aqs = windows::core::HSTRING::from(
        "System.Devices.Aep.ProtocolId:=\"{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}\" AND System.Devices.Aep.IsPaired:=System.StructuredQueryType.Boolean#True",
    );
    let mut known_connected: HashMap<String, bool> = HashMap::new();
    let mut initialized = false;

    while !should_stop() {
        if let Ok(op) = DeviceInformation::FindAllAsyncAqsFilter(&aqs) {
            if let Ok(coll) = op.get() {
                let count = coll.Size().unwrap_or(0);
                let mut current = HashMap::new();
                for i in 0..count {
                    if let Ok(dev) = coll.GetAt(i) {
                        let name = dev.Name().map(|h| h.to_string()).unwrap_or_default();
                        let id = dev.Id().map(|h| h.to_string()).unwrap_or_default();
                        let props = dev.Properties().ok();
                        let connected = props
                            .and_then(|p| {
                                p.Lookup(&windows::core::HSTRING::from("System.Devices.Aep.IsConnected"))
                                    .ok()
                            })
                            .and_then(|v| {
                                v.cast::<windows::Foundation::IPropertyValue>()
                                    .ok()
                                    .and_then(|pv| pv.GetBoolean().ok())
                            })
                            .unwrap_or(false);

                        if initialized {
                            if let Some(&was) = known_connected.get(&id) {
                                if was != connected && !name.is_empty() {
                                    let mut st = GLOBAL_STATE.lock().unwrap();
                                    st.bluetooth.device_name = name.clone();
                                    st.bluetooth.connected = connected;
                                    st.bluetooth.battery_percent = None;
                                    st.bluetooth.until =
                                        Some(Instant::now() + Duration::from_millis(2600));
                                }
                            }
                        }
                        current.insert(id, connected);
                    }
                }
                known_connected = current;
                initialized = true;
            }
        }
        std::thread::sleep(Duration::from_millis(1800));
    }

    unsafe { RoUninitialize() };
}
