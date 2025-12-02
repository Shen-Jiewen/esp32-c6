fn main() {
    // 确保在链接脚本更改时重新构建
    println!("cargo::rerun-if-changed=build.rs");
}
