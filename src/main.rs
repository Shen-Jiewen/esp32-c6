//! ESP32-C6 WiFi Access Point + Web Server
//!
//! 创建名为 "Javen" 的 WiFi 热点，并提供简单的网页服务

#![no_std]
#![no_main]

extern crate alloc;

use alloc::format;
use core::mem::MaybeUninit;
use edge_dhcp::{
    DhcpOption, Ipv4Addr, Packet,
    server::{Server, ServerOptions},
};
use embassy_executor::Spawner;
use embassy_net::{
    Config, Ipv4Address, Ipv4Cidr, Stack, StackResources, StaticConfigV4,
    tcp::TcpSocket,
    udp::{PacketMetadata, UdpSocket},
};
use embassy_time::{Duration, Timer};
use embedded_io_async::Write;
use esp_backtrace as _;
use esp_hal::{interrupt::software::SoftwareInterruptControl, rng::Rng, timer::timg::TimerGroup};
use esp_println::println;
use esp_radio::wifi::{AccessPointConfig, AuthMethod, ModeConfig, WifiController};
use static_cell::StaticCell;

esp_bootloader_esp_idf::esp_app_desc!();

// WiFi 配置
const SSID: &str = "Javen";
const PASSWORD: &str = "12345678"; // 至少8位密码

// 网络配置
const GATEWAY_IP: Ipv4Address = Ipv4Address::new(192, 168, 4, 1);
const STATIC_IP: Ipv4Cidr = Ipv4Cidr::new(Ipv4Address::new(192, 168, 4, 1), 24);

// DHCP 配置
const DHCP_IP_START: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 50);
const DHCP_IP_END: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 200);

// HTML 网页内容
const HTML_PAGE: &str = r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>ESP32-C6 Web Server</title>
    <style>
        body {
            font-family: Arial, sans-serif;
            display: flex;
            justify-content: center;
            align-items: center;
            min-height: 100vh;
            margin: 0;
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
        }
        .container {
            background: white;
            padding: 40px;
            border-radius: 20px;
            box-shadow: 0 10px 40px rgba(0,0,0,0.2);
            text-align: center;
            max-width: 400px;
        }
        h1 {
            color: #333;
            margin-bottom: 20px;
        }
        p {
            color: #666;
            line-height: 1.6;
        }
        .status {
            background: #4CAF50;
            color: white;
            padding: 10px 20px;
            border-radius: 25px;
            display: inline-block;
            margin-top: 20px;
        }
    </style>
</head>
<body>
    <div class="container">
        <h1>Welcome to Javen!</h1>
        <p>ESP32-C6 Web Server with Embassy</p>
        <p>This page is served from an ESP32-C6 microcontroller running Rust.</p>
        <div class="status">Online</div>
    </div>
</body>
</html>"#;

// 初始化堆内存
fn init_heap() {
    const HEAP_SIZE: usize = 72 * 1024;
    static HEAP: StaticCell<[MaybeUninit<u8>; 72 * 1024]> = StaticCell::new();
    let heap = HEAP.init([MaybeUninit::uninit(); HEAP_SIZE]);

    unsafe {
        esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
            heap.as_mut_ptr() as *mut u8,
            HEAP_SIZE,
            esp_alloc::MemoryCapability::Internal.into(),
        ));
    }
}

#[embassy_executor::task]
async fn wifi_task(mut controller: WifiController<'static>) {
    println!("WiFi task started");

    loop {
        if !matches!(controller.is_started(), Ok(true)) {
            println!("Starting WiFi...");

            // 使用 builder pattern 创建 AP 配置
            let ap_config = AccessPointConfig::default()
                .with_ssid(SSID.into())
                .with_password(PASSWORD.into())
                .with_auth_method(AuthMethod::Wpa2Personal);

            controller
                .set_config(&ModeConfig::AccessPoint(ap_config))
                .unwrap();
            controller.start_async().await.unwrap();

            println!("WiFi AP '{}' started!", SSID);
            println!("Connect to WiFi and visit http://{}", GATEWAY_IP);
        }

        Timer::after(Duration::from_secs(5)).await;
    }
}

#[embassy_executor::task]
async fn net_task(mut runner: embassy_net::Runner<'static, esp_radio::wifi::WifiDevice<'static>>) {
    runner.run().await;
}

// 获取当前时间（秒）
fn get_time() -> u64 {
    embassy_time::Instant::now().as_secs()
}

#[embassy_executor::task]
async fn dhcp_server_task(stack: Stack<'static>) {
    // 等待网络栈就绪
    loop {
        if stack.is_link_up() {
            break;
        }
        Timer::after(Duration::from_millis(500)).await;
    }

    println!("Starting DHCP server...");

    // DHCP 使用 UDP 端口 67 (服务器) 和 68 (客户端)
    let mut rx_meta = [PacketMetadata::EMPTY; 4];
    let mut rx_buffer = [0u8; 1024];
    let mut tx_meta = [PacketMetadata::EMPTY; 4];
    let mut tx_buffer = [0u8; 1024];

    let mut socket = UdpSocket::new(
        stack,
        &mut rx_meta,
        &mut rx_buffer,
        &mut tx_meta,
        &mut tx_buffer,
    );
    socket.bind(67).unwrap();

    println!("DHCP server listening on port 67");

    // 创建 DHCP 服务器配置
    let ip = Ipv4Addr::new(192, 168, 4, 1);
    let mut gw_buf = [ip];
    let server_options = ServerOptions::new(ip, Some(&mut gw_buf));

    // 创建 DHCP 服务器
    let mut server: Server<fn() -> u64, 8> = Server::new(get_time, ip);
    server.range_start = DHCP_IP_START;
    server.range_end = DHCP_IP_END;

    let mut buf = [0u8; 1500];
    let mut response_buf = [0u8; 1500];

    loop {
        let (n, _from) = match socket.recv_from(&mut buf).await {
            Ok(x) => x,
            Err(e) => {
                println!("DHCP recv error: {:?}", e);
                continue;
            }
        };

        // 解析 DHCP 请求包
        let request = match Packet::decode(&buf[..n]) {
            Ok(pkt) => pkt,
            Err(_) => {
                println!("DHCP: Invalid packet");
                continue;
            }
        };

        // 处理请求 - 使用 MessageType 作为默认值
        let mut opt_buf: [DhcpOption; 16] =
            core::array::from_fn(|_| DhcpOption::MessageType(edge_dhcp::MessageType::Discover));

        if let Some(response) = server.handle_request(&mut opt_buf, &server_options, &request) {
            // DHCP 响应通常广播到 255.255.255.255:68
            let target =
                embassy_net::IpEndpoint::new(embassy_net::IpAddress::v4(255, 255, 255, 255), 68);

            match response.encode(&mut response_buf) {
                Ok(encoded) => {
                    if let Err(e) = socket.send_to(encoded, target).await {
                        println!("DHCP send error: {:?}", e);
                    } else {
                        println!("DHCP: Responded to client");
                    }
                }
                Err(e) => {
                    println!("DHCP encode error: {:?}", e);
                }
            }
        }
    }
}

#[embassy_executor::task]
async fn web_server_task(stack: Stack<'static>) {
    // 等待网络栈就绪
    loop {
        if stack.is_link_up() {
            break;
        }
        Timer::after(Duration::from_millis(500)).await;
    }

    println!("Network is up! Starting web server...");
    println!("Web server running on http://{}:80", GATEWAY_IP);

    let mut rx_buffer = [0u8; 4096];
    let mut tx_buffer = [0u8; 4096];

    loop {
        let mut socket = TcpSocket::new(stack, &mut rx_buffer, &mut tx_buffer);
        socket.set_timeout(Some(Duration::from_secs(10)));

        println!("Waiting for connection on port 80...");

        if let Err(e) = socket.accept(80).await {
            println!("Accept error: {:?}", e);
            continue;
        }

        println!("Client connected!");

        let mut buf = [0u8; 1024];
        match socket.read(&mut buf).await {
            Ok(0) => {
                println!("Client closed connection");
            }
            Ok(n) => {
                let request = core::str::from_utf8(&buf[..n]).unwrap_or("");
                println!("Request: {} bytes", n);

                // 简单解析 HTTP 请求
                if request.starts_with("GET") {
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=UTF-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        HTML_PAGE.len(),
                        HTML_PAGE
                    );

                    if let Err(e) = socket.write_all(response.as_bytes()).await {
                        println!("Write error: {:?}", e);
                    }
                }
            }
            Err(e) => {
                println!("Read error: {:?}", e);
            }
        }

        socket.close();
        Timer::after(Duration::from_millis(100)).await;
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    println!("ESP32-C6 WiFi AP + Web Server starting...");

    // 初始化堆内存
    init_heap();

    let peripherals = esp_hal::init(esp_hal::Config::default());

    // 初始化 esp-rtos
    let sw_int = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, sw_int.software_interrupt0);

    // 初始化随机数生成器
    let rng = Rng::new();

    // 初始化 esp-radio (使用 StaticCell 保持 'static 生命周期)
    static RADIO_CONTROLLER: StaticCell<esp_radio::Controller<'static>> = StaticCell::new();
    let radio_controller = RADIO_CONTROLLER.init(esp_radio::init().unwrap());

    // 初始化 WiFi
    let wifi_config = esp_radio::wifi::Config::default();
    let (controller, interfaces) =
        esp_radio::wifi::new(radio_controller, peripherals.WIFI, wifi_config).unwrap();

    // 使用 AP 模式的 WiFi 设备
    let wifi_interface = interfaces.ap;

    // 网络配置 - AP 模式使用静态 IP
    let config = Config::ipv4_static(StaticConfigV4 {
        address: STATIC_IP,
        gateway: Some(GATEWAY_IP),
        dns_servers: Default::default(),
    });

    // 生成随机种子
    let seed = (rng.random() as u64) << 32 | rng.random() as u64;

    // 初始化网络栈 (需要更多 socket 资源用于 DHCP)
    static RESOURCES: StaticCell<StackResources<5>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        wifi_interface,
        config,
        RESOURCES.init(StackResources::new()),
        seed,
    );

    // 启动任务
    spawner.spawn(wifi_task(controller)).ok();
    spawner.spawn(net_task(runner)).ok();
    spawner.spawn(dhcp_server_task(stack)).ok();
    spawner.spawn(web_server_task(stack)).ok();

    println!("All tasks spawned!");

    // 主循环 - 保持运行
    loop {
        Timer::after(Duration::from_secs(60)).await;
    }
}
