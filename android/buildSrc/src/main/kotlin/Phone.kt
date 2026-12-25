enum class Phone(val abi: String, val target: String) {
    ARM("arm64-v8a", "aarch64-linux-android"),
    INTEL("x86_64", "x86_64-linux-android"),
}
