# ESP32-C6 WiFi AP + Web Server

基于 Rust 和 Embassy 异步框架的 ESP32-C6 WiFi 热点 + Web 服务器项目。

## 功能特性

- 创建名为 "Javen" 的 WiFi 热点 (WPA2 加密)
- 内置 DHCP 服务器，自动为连接设备分配 IP 地址
- 提供简洁美观的 Web 页面服务
- 完全使用 Rust 编写，无需 C/C++ 依赖
- 基于 Embassy 异步运行时，高效利用系统资源

## 技术栈

- **芯片**: ESP32-C6 (RISC-V 架构)
- **语言**: Rust (nightly)
- **异步运行时**: Embassy
- **网络栈**: embassy-net
- **WiFi 驱动**: esp-radio
- **DHCP 服务器**: edge-dhcp

## 网络配置

| 配置项 | 值 |
|--------|-----|
| SSID | Javen |
| 密码 | 12345678 |
| 网关 IP | 192.168.4.1 |
| DHCP 范围 | 192.168.4.50 - 192.168.4.200 |
| Web 服务端口 | 80 |

## 快速开始

### 环境准备

1. 安装 Rust nightly 工具链：

```bash
rustup install nightly
rustup component add rust-src --toolchain nightly
```

2. 安装 RISC-V 目标：

```bash
rustup target add riscv32imac-unknown-none-elf
```

3. 安装 espflash 工具：

```bash
cargo install espflash
```

### 编译与烧录

```bash
# 编译项目
cargo build --release

# 烧录并监控串口输出
cargo run --release
```

或者直接使用：

```bash
espflash flash --monitor target/riscv32imac-unknown-none-elf/release/esp32-c6-embassy
```

## 使用方法

1. 将固件烧录到 ESP32-C6 开发板
2. 使用手机或电脑搜索 WiFi 热点 "Javen"
3. 输入密码 `12345678` 连接
4. 打开浏览器访问 `http://192.168.4.1`
5. 即可看到 Web 页面

## 项目结构

```
esp32-c6/
├── .cargo/
│   └── config.toml      # Cargo 编译配置
├── .github/
│   └── workflows/
│       └── ci.yml       # GitHub Actions CI 配置
├── src/
│   └── main.rs          # 主程序源码
├── Cargo.toml           # 项目依赖配置
├── build.rs             # 构建脚本
└── rust-toolchain.toml  # Rust 工具链配置
```

## CI/CD

项目配置了 GitHub Actions 自动化流程：

- **Check**: 代码格式检查 (rustfmt) 和静态分析 (clippy)
- **Build**: 编译 release 版本并生成固件二进制文件
- **Release**: 当推送版本标签时自动创建 Release

## 许可证

本项目采用 MIT 或 Apache-2.0 双许可证。
