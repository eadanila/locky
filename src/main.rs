use std::{process, thread, time};

use rusb::{Device,UsbContext};
use yubikey::YubiKey;

const SAVED_SERIAL: u32 = [serial number]; //TODO: read this from env or command line arg
const VENDOR_ID: u16 = 4176;
const PRODUCT_ID: u16 = 1031;
const GRACE_PERIOD_MS: u128 = 1000;

// check the yubikey serial to prevent other people's keys keeping the system unlocked
fn verify_key() -> bool {
    let key = YubiKey::open();
    match key {
        Ok(key) => { return key.serial().0 == SAVED_SERIAL; }
        Err(_) => { return false; }
    };
}

// checks that the (bus, port, vendor_id, product_id) is still present every 100ms
// returns when it is no longer present
fn wait_for_disconnect<T: UsbContext>(tgt: &Device<T>) {
    loop {
        let mut found = false;
        let devs = rusb::devices().expect("Could not enumerate USB devices");
        for dev in devs.iter() {
            let dev_desc = dev.device_descriptor().expect("Could not read device descriptor");
            let tgt_desc = tgt.device_descriptor().expect("Could not read target device descriptor");
            if dev.bus_number() == tgt.bus_number() &&
               dev.port_number() == tgt.port_number() &&
               dev_desc.vendor_id() == tgt_desc.vendor_id() &&
               dev_desc.product_id() == tgt_desc.product_id() {
                   found = true;
                   break;
            }
        }
        if !found { break; }
        thread::sleep(time::Duration::from_millis(100));
    }
}

// waits for the correct key to be inserted, waits for it to disconnect, and triggers a lock after a grace period
// TODO: make grace period configurable from env or command line arg
fn watch_key() {
    let mut connected = false;
    let mut disconnect_wd = time::Instant::now();
    loop {
        let devs = rusb::devices().expect("Could not enumerate USB devices");
        for dev in devs.iter() {
            let descriptor = dev.device_descriptor().expect("Could not read device descriptor");
            if descriptor.vendor_id() == VENDOR_ID && descriptor.product_id() == PRODUCT_ID && verify_key() {
                connected = true;
                wait_for_disconnect(&dev);
                disconnect_wd = time::Instant::now();
            }
        }

        // check that the grace period expired before declaring the key disconnected and locking
        if connected && disconnect_wd.elapsed().as_millis() > GRACE_PERIOD_MS {
            connected = false; // officially disconnected, don't need to run lock again
            println!("Grace period expired. Locking session.");
            process::Command::new("dbus-send")
                .arg("--type=method_call")
                .arg("--dest=org.gnome.ScreenSaver")
                .arg("/org/gnome/ScreenSaver")
                .arg("org.gnome.ScreenSaver.Lock")
                .spawn()
                .expect("Failed to call gnome lock screen");
        }
        thread::sleep(time::Duration::from_millis(100));
    }
}

fn main() {
    watch_key();
}
