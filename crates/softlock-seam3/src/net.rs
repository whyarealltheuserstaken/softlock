//! Seam 3 per-PID outbound network capture via Windows IP Helper tables.

use std::collections::BTreeSet;
use std::net::{Ipv4Addr, Ipv6Addr};

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP_STATE_LISTEN, MIB_TCP6ROW_OWNER_PID,
    MIB_TCP6TABLE_OWNER_PID, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID,
    MIB_UDP6TABLE_OWNER_PID, MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
    UDP_TABLE_OWNER_PID,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

/// Returns formatted TCP/UDP socket endpoints currently owned by any PID in
/// `pids`, excluding passive TCP `LISTEN` sockets.
pub fn outbound_connections_for_pids(pids: &[u32]) -> Vec<String> {
    if pids.is_empty() {
        return Vec::new();
    }
    let watched: BTreeSet<u32> = pids.iter().copied().collect();
    let mut found = BTreeSet::new();
    collect_tcp4(&watched, &mut found);
    collect_tcp6(&watched, &mut found);
    collect_udp4(&watched, &mut found);
    collect_udp6(&watched, &mut found);
    found.into_iter().collect()
}

fn port_from_network_dword(raw: u32) -> u16 {
    u16::from_be((raw & 0xFFFF) as u16)
}

fn collect_tcp4(watched: &BTreeSet<u32>, out: &mut BTreeSet<String>) {
    let mut size = 0u32;
    let first = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            u32::from(AF_INET.0),
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 || size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize + 1024];
    let mut len = buf.len() as u32;
    let code = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut len,
            false,
            u32::from(AF_INET.0),
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if code != 0 || (len as usize) < std::mem::size_of::<MIB_TCPTABLE_OWNER_PID>() {
        return;
    }
    let table_ptr = buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>();
    let count = unsafe { (*table_ptr).dwNumEntries as usize };
    let first_row =
        unsafe { std::ptr::addr_of!((*table_ptr).table) }.cast::<MIB_TCPROW_OWNER_PID>();
    for idx in 0..count {
        let row = unsafe { &*first_row.add(idx) };
        if !watched.contains(&row.dwOwningPid) || row.dwState == MIB_TCP_STATE_LISTEN.0 as u32 {
            continue;
        }
        let remote_ip = Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes());
        let remote_port = port_from_network_dword(row.dwRemotePort);
        out.insert(format!(
            "pid={} tcp4 {}:{} state={}",
            row.dwOwningPid, remote_ip, remote_port, row.dwState
        ));
    }
}

fn collect_tcp6(watched: &BTreeSet<u32>, out: &mut BTreeSet<String>) {
    let mut size = 0u32;
    let first = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            u32::from(AF_INET6.0),
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 || size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize + 1024];
    let mut len = buf.len() as u32;
    let code = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut len,
            false,
            u32::from(AF_INET6.0),
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if code != 0 || (len as usize) < std::mem::size_of::<MIB_TCP6TABLE_OWNER_PID>() {
        return;
    }
    let table_ptr = buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>();
    let count = unsafe { (*table_ptr).dwNumEntries as usize };
    let first_row =
        unsafe { std::ptr::addr_of!((*table_ptr).table) }.cast::<MIB_TCP6ROW_OWNER_PID>();
    for idx in 0..count {
        let row = unsafe { &*first_row.add(idx) };
        if !watched.contains(&row.dwOwningPid) || row.dwState == MIB_TCP_STATE_LISTEN.0 as u32 {
            continue;
        }
        let remote_ip = Ipv6Addr::from(row.ucRemoteAddr);
        let remote_port = port_from_network_dword(row.dwRemotePort);
        out.insert(format!(
            "pid={} tcp6 [{}]:{} state={}",
            row.dwOwningPid, remote_ip, remote_port, row.dwState
        ));
    }
}

fn collect_udp4(watched: &BTreeSet<u32>, out: &mut BTreeSet<String>) {
    let mut size = 0u32;
    let first = unsafe {
        GetExtendedUdpTable(
            None,
            &mut size,
            false,
            u32::from(AF_INET.0),
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 || size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize + 1024];
    let mut len = buf.len() as u32;
    let code = unsafe {
        GetExtendedUdpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut len,
            false,
            u32::from(AF_INET.0),
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if code != 0 || (len as usize) < std::mem::size_of::<MIB_UDPTABLE_OWNER_PID>() {
        return;
    }
    let table_ptr = buf.as_ptr().cast::<MIB_UDPTABLE_OWNER_PID>();
    let count = unsafe { (*table_ptr).dwNumEntries as usize };
    let first_row =
        unsafe { std::ptr::addr_of!((*table_ptr).table) }.cast::<MIB_UDPROW_OWNER_PID>();
    for idx in 0..count {
        let row = unsafe { &*first_row.add(idx) };
        if !watched.contains(&row.dwOwningPid) {
            continue;
        }
        let local_port = port_from_network_dword(row.dwLocalPort);
        out.insert(format!("pid={} udp4 :{}", row.dwOwningPid, local_port));
    }
}

fn collect_udp6(watched: &BTreeSet<u32>, out: &mut BTreeSet<String>) {
    let mut size = 0u32;
    let first = unsafe {
        GetExtendedUdpTable(
            None,
            &mut size,
            false,
            u32::from(AF_INET6.0),
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if first != ERROR_INSUFFICIENT_BUFFER.0 && first != 0 || size == 0 {
        return;
    }
    let mut buf = vec![0u8; size as usize + 1024];
    let mut len = buf.len() as u32;
    let code = unsafe {
        GetExtendedUdpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut len,
            false,
            u32::from(AF_INET6.0),
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if code != 0 || (len as usize) < std::mem::size_of::<MIB_UDP6TABLE_OWNER_PID>() {
        return;
    }
    let table_ptr = buf.as_ptr().cast::<MIB_UDP6TABLE_OWNER_PID>();
    let count = unsafe { (*table_ptr).dwNumEntries as usize };
    let first_row =
        unsafe { std::ptr::addr_of!((*table_ptr).table) }.cast::<MIB_UDP6ROW_OWNER_PID>();
    for idx in 0..count {
        let row = unsafe { &*first_row.add(idx) };
        if !watched.contains(&row.dwOwningPid) {
            continue;
        }
        let local_port = port_from_network_dword(row.dwLocalPort);
        out.insert(format!("pid={} udp6 :{}", row.dwOwningPid, local_port));
    }
}

#[cfg(test)]
mod tests {
    use std::net::{TcpListener, TcpStream};

    use super::outbound_connections_for_pids;

    #[test]
    fn detects_active_outbound_tcp_socket_for_current_pid() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let _client = TcpStream::connect(addr).expect("connect");
        let _server = listener.accept().expect("accept");

        let conns = outbound_connections_for_pids(&[std::process::id()]);
        assert!(
            conns
                .iter()
                .any(|c| c.contains("tcp4 127.0.0.1:") && c.contains(&addr.port().to_string())),
            "expected outbound connection to {}, got {conns:?}",
            addr
        );
    }
}
