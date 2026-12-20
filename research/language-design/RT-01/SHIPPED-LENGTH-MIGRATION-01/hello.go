package main

import (
    "os"
    "syscall"
)

func byteLength(bytes []byte) int {
    size := 0
    for range bytes {
        size++
    }
    return size
}

func main() {
    message := []byte("Hello, world!\n")
    for byteLength(message) != 0 {
        written, err := syscall.Write(1, message[:byteLength(message)])
        if err == syscall.EINTR {
            continue
        }
        if err != nil || written <= 0 {
            os.Exit(1)
        }
        message = message[written:]
    }
}
