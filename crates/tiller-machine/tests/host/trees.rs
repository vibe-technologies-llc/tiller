use std::{fs, os::unix::fs::symlink, path::Path};

use tempfile::TempDir;

pub struct Built(TempDir);

impl Built {
    pub fn empty() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub fn root(&self) -> &Path {
        self.0.path()
    }

    pub fn file(&self, path: &str, text: &str) -> &Self {
        let path = self.root().join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self
    }

    pub fn files(&self, folder: &str, files: &[(&str, &str)]) -> &Self {
        for (name, text) in files {
            self.file(&format!("{folder}/{name}"), text);
        }

        self
    }

    pub fn link(&self, path: &str, target: &str) -> &Self {
        let path = self.root().join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        symlink(target, path).unwrap();
        self
    }

    pub fn interface(&self, name: &str, about: &[(&str, &str)]) -> &Self {
        self.files(&format!("sys/class/net/{name}"), about)
    }
}

pub fn pi_4() -> Built {
    let pi = Built::empty();

    pi.file(
        "proc/cpuinfo",
        "processor\t: 0\nBogoMIPS\t: 108.00\n\nprocessor\t: 1\nBogoMIPS\t: 108.00\n\n\
         processor\t: 2\nBogoMIPS\t: 108.00\n\nprocessor\t: 3\nBogoMIPS\t: 108.00\n\n\
         Hardware\t: BCM2835\nRevision\t: c03111\nSerial\t\t: 10000000a3b1c2d4\n\
         Model\t\t: Raspberry Pi 4 Model B Rev 1.1\n",
    )
    .file(
        "proc/meminfo",
        "MemTotal:        3884360 kB\nMemFree:         2571288 kB\nMemAvailable:    3353104 kB\n",
    )
    .file(
        "proc/stat",
        "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 50 0 50 400 0 0 0 0 0 0\nintr 1 2 3\n",
    )
    .file(
        "proc/net/dev",
        "Inter-|   Receive                                                |  Transmit\n \
         face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs \
         drop fifo colls carrier compressed\n  \
         wlan0: 1000 10 1 2 0 0 0 0 500 5 3 4 0 0 0 0\n",
    )
    .file("proc/uptime", "2876970.38 11404521.12\n")
    .file("proc/self/status", "Name:\ttillerd\nVmRSS:\t   18380 kB\n")
    .file(
        "proc/self/cgroup",
        "0::/system.slice/system-tillerd.slice/tillerd@pi.service\n",
    )
    .file(
        "proc/812/cgroup",
        "0::/system.slice/klipper-voron.service\n",
    )
    .file("proc/sys/kernel/osrelease", "6.1.21-v8+\n")
    .file(
        "etc/passwd",
        "root:x:0:0:root:/root:/bin/bash\npi:x:1000:1000:,,,:/home/pi:/bin/bash\n",
    )
    .file(
        "etc/os-release",
        "PRETTY_NAME=\"Debian GNU/Linux 11 (bullseye)\"\nNAME=\"Debian GNU/Linux\"\n\
         VERSION_ID=\"11\"\nVERSION=\"11 (bullseye)\"\nVERSION_CODENAME=bullseye\nID=debian\n",
    )
    .files(
        "sys/block/mmcblk0/device",
        &[
            ("manfid", "0x000003\n"),
            ("oemid", "0x5344\n"),
            ("name", "SU32G\n"),
            ("serial", "0x3ba0c1d2\n"),
            ("date", "04/2018\n"),
            ("hwrev", "0x8\n"),
            ("fwrev", "0x0\n"),
        ],
    )
    .file("sys/block/mmcblk0/size", "62333952\n")
    .file("sys/class/thermal/thermal_zone0/temp", "45277\n")
    .file(
        "sys/bus/platform/drivers/raspberrypi-firmware/soc:firmware/get_throttled",
        "50005\n",
    );

    pi.interface(
        "wlan0",
        &[
            ("type", "1\n"),
            ("operstate", "up\n"),
            ("ifindex", "3\n"),
            ("address", "dc:a6:32:00:00:01\n"),
        ],
    )
    .interface(
        "eth0",
        &[
            ("type", "1\n"),
            ("operstate", "down\n"),
            ("ifindex", "2\n"),
            ("address", "dc:a6:32:00:00:00\n"),
        ],
    )
    .interface(
        "can0",
        &[
            ("type", "280\n"),
            ("flags", "0x40081\n"),
            ("ifindex", "4\n"),
            ("tx_queue_len", "128\n"),
        ],
    )
    .link("sys/class/net/can0/device/driver", "/drivers/gs_usb");

    pi_ports(&pi);
    pi
}

fn pi_ports(pi: &Built) {
    let uart = "sys/devices/platform/soc/fe201000.serial";
    let board = "sys/devices/platform/usb1/1-1";
    let port = "1-1:1.0";

    pi.link(&format!("{uart}/driver"), "/drivers/uart-pl011")
        .link(&format!("{uart}/fe201000.serial:0/driver"), "/drivers/ctrl")
        .link(
            &format!("{uart}/fe201000.serial:0/fe201000.serial:0.0/driver"),
            "/drivers/port",
        )
        .files(
            "sys/class/tty/ttyAMA0",
            &[
                ("uartclk", "48000000\n"),
                ("port", "0x0\n"),
                ("type", "32\n"),
            ],
        )
        .link(
            "sys/class/tty/ttyAMA0/device",
            "../../../devices/platform/soc/fe201000.serial/fe201000.serial:0/fe201000.serial:0.0",
        )
        .files(
            "sys/class/tty/ttyS7",
            &[("uartclk", "0\n"), ("port", "0x0\n"), ("type", "0\n")],
        )
        .link(
            "sys/class/tty/ttyS7/device",
            "../../../devices/platform/soc/fe201000.serial",
        )
        .file("sys/class/tty/tty1/dev", "4:1\n");

    pi.files(
        board,
        &[
            ("busnum", "1\n"),
            ("devnum", "4\n"),
            ("idVendor", "1d50\n"),
            ("idProduct", "614e\n"),
            ("bDeviceClass", "02\n"),
            ("bDeviceSubClass", "00\n"),
            ("bDeviceProtocol", "00\n"),
            ("manufacturer", "Klipper\n"),
            ("product", "stm32f446xx\n"),
            ("serial", "1C0011001451323138373333\n"),
        ],
    )
    .link(&format!("{board}/{port}/driver"), "/drivers/cdc_acm")
    .link(
        "sys/class/tty/ttyACM0/device",
        &format!("../../../devices/platform/usb1/1-1/{port}"),
    )
    .link(
        "sys/bus/usb/devices/1-1",
        "../../../devices/platform/usb1/1-1",
    )
    .file(&format!("{board}/{port}/bInterfaceClass"), "02\n")
    .link(
        &format!("sys/bus/usb/devices/{port}"),
        &format!("../../../devices/platform/usb1/1-1/{port}"),
    )
    .link(
        "dev/serial/by-id/usb-Klipper_stm32f446xx-if00",
        "../../ttyACM0",
    )
    .link("dev/serial/by-path/platform-usb-0:1:1.0", "../../ttyACM0")
    .link(
        "sys/class/video4linux/video0/device",
        "../../../devices/platform/usb1/1-1",
    )
    .file("sys/class/video4linux/video0/name", "HD Webcam: HD\n")
    .file("sys/class/video4linux/video1/name", "HD Webcam: Meta\n")
    .file("sys/class/video4linux/video10/name", "Decoder\n")
    .file(
        "usr/share/misc/usb.ids",
        "1d50  OpenMoko, Inc.\n\t614e  Klipper 3d-Printer Firmware\n\
         C 02  Communications\n\t00  ?\n",
    );
}

pub fn x86_laptop() -> Built {
    let laptop = Built::empty();

    laptop
        .file(
            "proc/cpuinfo",
            "processor\t: 0\nmodel\t\t: 142\nmodel name\t: Intel(R) Core(TM) i5-8250U CPU @ 1.60GHz\
             \n\nprocessor\t: 1\nmodel\t\t: 142\nmodel name\t: Intel(R) Core(TM) i5-8250U CPU\n",
        )
        .file("proc/meminfo", "MemTotal:       16262144 kB\n")
        .file(
            "proc/self/cgroup",
            "0::/user.slice/user-1000.slice/user@1000.service/app.slice/foot.service\n",
        )
        .file(
            "etc/os-release",
            "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 22.04.3 LTS\"\nVERSION_ID=\"22.04\"\n\
             VERSION=\"22.04.3 LTS (Jammy Jellyfish)\"\nID=ubuntu\nID_LIKE=debian\n",
        )
        .files(
            "sys/class/hwmon/hwmon0",
            &[("name", "acpitz\n"), ("temp1_input", "20000\n")],
        )
        .files(
            "sys/class/hwmon/hwmon3",
            &[("name", "coretemp\n"), ("temp1_input", "61000\n")],
        )
        .file("sys/class/thermal/thermal_zone0/temp", "20000\n");

    laptop
}

pub fn container() -> Built {
    let container = Built::empty();

    container
        .file(".dockerenv", "")
        .file("proc/cpuinfo", "processor\t: 0\nmodel name\t: AMD EPYC\n")
        .file("proc/self/cgroup", "0::/\n")
        .file("proc/1/cgroup", "0::/\n")
        .file(
            "usr/lib/os-release",
            "NAME=\"Alpine Linux\"\nID=alpine\nVERSION_ID=3.20.1\n",
        );

    container
}
