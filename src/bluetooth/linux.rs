use std::io;
use std::mem;
use std::os::fd::RawFd;
use std::os::raw::{c_int, c_void};

const AF_BLUETOOTH: c_int = 31;
const SHUT_RDWR: c_int = 2;
const SOCK_SEQPACKET: c_int = 5;
const BTPROTO_L2CAP: c_int = 0;
const SOL_L2CAP: c_int = 6;
const L2CAP_LM: c_int = 0x03;
const L2CAP_LM_AUTH: c_int = 0x0002;
const L2CAP_LM_ENCRYPT: c_int = 0x0004;
const L2CAP_LM_RELIABLE: c_int = 0x0010;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct BdAddr {
    b: [u8; 6],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct SockAddrL2 {
    l2_family: u16,
    l2_psm: u16,
    l2_bdaddr: BdAddr,
    l2_cid: u16,
    l2_bdaddr_type: u8,
}

#[derive(Debug)]
pub struct L2capSocket {
    fd: RawFd,
}

unsafe extern "C" {
    fn socket(domain: c_int, kind: c_int, protocol: c_int) -> c_int;
    fn connect(fd: c_int, addr: *const c_void, len: u32) -> c_int;
    fn read(fd: c_int, buf: *mut c_void, count: usize) -> isize;
    fn write(fd: c_int, buf: *const c_void, count: usize) -> isize;
    fn close(fd: c_int) -> c_int;
    fn dup(fd: c_int) -> c_int;
    fn shutdown(fd: c_int, how: c_int) -> c_int;
    fn setsockopt(
        fd: c_int,
        level: c_int,
        optname: c_int,
        optval: *const c_void,
        optlen: u32,
    ) -> c_int;
}

impl L2capSocket {
    pub fn connect_psm(mac: &str, psm: u16) -> io::Result<Self> {
        let bdaddr = parse_bdaddr(mac)?;
        let fd = unsafe { socket(AF_BLUETOOTH, SOCK_SEQPACKET, BTPROTO_L2CAP) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }

        let socket = Self { fd };
        let _ = socket.set_link_mode();

        let addr = SockAddrL2 {
            l2_family: AF_BLUETOOTH as u16,
            l2_psm: psm.to_le(),
            l2_bdaddr: bdaddr,
            l2_cid: 0,
            l2_bdaddr_type: 0,
        };

        let rc = unsafe {
            connect(
                socket.fd,
                &addr as *const SockAddrL2 as *const c_void,
                mem::size_of::<SockAddrL2>() as u32,
            )
        };
        if rc < 0 {
            let error = io::Error::last_os_error();
            drop(socket);
            return Err(error);
        }

        Ok(socket)
    }

    pub fn try_clone(&self) -> io::Result<Self> {
        let fd = unsafe { dup(self.fd) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { fd })
    }

    pub fn read_packet(&mut self) -> io::Result<Vec<u8>> {
        let mut buffer = vec![0u8; 4096];
        let read = unsafe { read(self.fd, buffer.as_mut_ptr() as *mut c_void, buffer.len()) };
        if read < 0 {
            return Err(io::Error::last_os_error());
        }
        if read == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "L2CAP socket closed",
            ));
        }
        buffer.truncate(read as usize);
        Ok(buffer)
    }

    pub fn send_packet(&mut self, packet: &[u8]) -> io::Result<()> {
        let written = unsafe { write(self.fd, packet.as_ptr() as *const c_void, packet.len()) };
        if written < 0 {
            return Err(io::Error::last_os_error());
        }
        if written as usize != packet.len() {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                format!("short L2CAP write: {written}/{}", packet.len()),
            ));
        }
        Ok(())
    }

    pub fn shutdown(&self) {
        unsafe {
            shutdown(self.fd, SHUT_RDWR);
        }
    }

    fn set_link_mode(&self) -> io::Result<()> {
        let mode: c_int = L2CAP_LM_AUTH | L2CAP_LM_ENCRYPT | L2CAP_LM_RELIABLE;
        let rc = unsafe {
            setsockopt(
                self.fd,
                SOL_L2CAP,
                L2CAP_LM,
                &mode as *const c_int as *const c_void,
                mem::size_of::<c_int>() as u32,
            )
        };
        if rc < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

impl Drop for L2capSocket {
    fn drop(&mut self) {
        unsafe {
            close(self.fd);
        }
    }
}

fn parse_bdaddr(mac: &str) -> io::Result<BdAddr> {
    let parts = mac.split(':').collect::<Vec<_>>();
    if parts.len() != 6 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("invalid Bluetooth address: {mac}"),
        ));
    }

    let mut normal = [0u8; 6];
    for (index, part) in parts.iter().enumerate() {
        if part.len() != 2 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid Bluetooth address: {mac}"),
            ));
        }
        normal[index] = u8::from_str_radix(part, 16).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid Bluetooth address: {mac}"),
            )
        })?;
    }

    normal.reverse();
    Ok(BdAddr { b: normal })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bluez_bdaddr_order() {
        let parsed = parse_bdaddr("50:F3:51:E8:94:5E").unwrap();
        assert_eq!(parsed.b, [0x5E, 0x94, 0xE8, 0x51, 0xF3, 0x50]);
    }

    #[test]
    fn rejects_bad_bdaddr() {
        assert!(parse_bdaddr("50:F3:51:E8:94").is_err());
        assert!(parse_bdaddr("50:F3:51:E8:94:XX").is_err());
    }
}
