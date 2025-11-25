use rppal::gpio::{Gpio, OutputPin};
use std::sync::{Arc, Mutex};

pub struct RelayController {
    pins: Vec<Mutex<OutputPin>>,
}

impl RelayController {
    /// Initialize controller with GPIO pin numbers
    pub fn new(pin_numbers: &[u8]) -> anyhow::Result<Arc<Self>> {
        let gpio = Gpio::new()?;
        let mut pins = Vec::new();

        for &pin_num in pin_numbers {
            let pin = gpio.get(pin_num)?.into_output();
            pins.push(Mutex::new(pin));
        }

        Ok(Arc::new(Self { pins }))
    }

    /// Turn on a relay (high)
    pub fn set_high(&self, channel: usize) -> anyhow::Result<()> {
        if let Some(pin) = self.pins.get(channel) {
            let mut p = pin.lock().unwrap();
            p.set_high();
        }
        Ok(())
    }

    /// Turn off a relay (low)
    pub fn set_low(&self, channel: usize) -> anyhow::Result<()> {
        if let Some(pin) = self.pins.get(channel) {
            let mut p = pin.lock().unwrap();
            p.set_low();
        }
        Ok(())
    }

    /// Toggle a relay
    pub fn toggle(&self, channel: usize) -> anyhow::Result<()> {
        if let Some(pin) = self.pins.get(channel) {
            let mut p = pin.lock().unwrap();
            p.toggle();
        }
        Ok(())
    }

    /// Turns all pins off
    pub fn all_off(&self) {
        let pin_count = self.pins.len();
        for i in 0..pin_count {
            self.set_low(i).unwrap();
        }
    }

    /// Turns all pins on
    pub fn all_on(&self) {
        let pin_count = self.pins.len();
        for i in 0..pin_count {
            self.set_high(i).unwrap();
        }
    }
}
