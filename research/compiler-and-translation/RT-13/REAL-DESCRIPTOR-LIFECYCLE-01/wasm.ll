; Execute the normalized lifecycle through three real WASI descriptor calls.
target triple = "wasm32-unknown-unknown"

@payload = private constant [3 x i8] c"abc"
@iov = private global { ptr, i32 } zeroinitializer, align 4
@written = private global i32 0, align 4
@stat = private global [24 x i8] zeroinitializer, align 8

declare i32 @fd_write(i32, ptr, i32, ptr) #0
declare i32 @fd_close(i32) #1
declare i32 @fd_fdstat_get(i32, ptr) #2

define void @_initialize() {
  ret void
}

define i32 @perform(i32 %fd, i32 %length, i32 %skip_close) {
entry:
  %valid = icmp ule i32 %length, 3
  br i1 %valid, label %write, label %invalid

invalid:
  ret i32 4

write:
  store ptr @payload, ptr @iov, align 4
  %len = getelementptr inbounds { ptr, i32 }, ptr @iov, i32 0, i32 1
  store i32 %length, ptr %len, align 4
  store i32 0, ptr @written, align 4
  %write_error = call i32 @fd_write(i32 %fd, ptr @iov, i32 1, ptr @written)
  %written_count = load i32, ptr @written, align 4
  %write_not_ok = icmp ne i32 %write_error, 0
  %short_write = icmp ne i32 %written_count, %length
  %write_failed = or i1 %write_not_ok, %short_write
  %write_flag = zext i1 %write_failed to i32
  %fault = icmp ne i32 %skip_close, 0
  br i1 %fault, label %omit, label %release

omit:
  ret i32 %write_flag

release:
  %close_error = call i32 @fd_close(i32 %fd)
  %close_failed = icmp ne i32 %close_error, 0
  %close_flag = select i1 %close_failed, i32 2, i32 0
  %result = or i32 %write_flag, %close_flag
  ret i32 %result
}

define i32 @probe(i32 %fd) {
  %result = call i32 @fd_fdstat_get(i32 %fd, ptr @stat)
  ret i32 %result
}

attributes #0 = { "wasm-import-module"="wasi_snapshot_preview1" "wasm-import-name"="fd_write" }
attributes #1 = { "wasm-import-module"="wasi_snapshot_preview1" "wasm-import-name"="fd_close" }
attributes #2 = { "wasm-import-module"="wasi_snapshot_preview1" "wasm-import-name"="fd_fdstat_get" }
