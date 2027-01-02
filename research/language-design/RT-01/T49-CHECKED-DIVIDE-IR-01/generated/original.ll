; ModuleID = 'llmlang_native.912a579f6a84a732-cgu.0'
source_filename = "llmlang_native.912a579f6a84a732-cgu.0"
target datalayout = "e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-i128:128-f80:128-n8:16:32:64-S128"
target triple = "x86_64-unknown-linux-gnu"

@alloc_47a9fcc54a70f4138700e5e5389aa60e = private unnamed_addr constant <{ [93 x i8] }> <{ [93 x i8] c"unsafe precondition(s) violated: ptr::offset requires the address calculation to not overflow" }>, align 1
@_ZN14llmlang_native12llmlang_simd8FEATURES17h69011311fd49143dE = internal global <{ [1 x i8] }> zeroinitializer, align 1
@alloc_39176e7a73ac80368e8a9290543834d3 = private unnamed_addr constant <{ [23 x i8] }> <{ [23 x i8] c"/t49-capture/package.rs" }>, align 1
@alloc_0be4b699a69090670bf244cf52e84882 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00\F9\00\00\00" }>, align 8
@alloc_639ef20f04c86ebc74636a7ea18d3222 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00\17\01\00\00" }>, align 8
@alloc_af014330c90fc7351705fd63c2237977 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00$\02\00\00" }>, align 8
@alloc_a8f851162c92c0c8164b727f02b2b801 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00\8E\02\00\00" }>, align 8
@alloc_2756ab3261d0c95ccb6e8fb795e213b3 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00\FC\03\00\00" }>, align 8
@alloc_ed5bf279834271a1813d091f3532f892 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00f\04\00\00" }>, align 8
@alloc_5c2756f1cb35920c9f4e008071215b34 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00\D7\04\00\00" }>, align 8
@alloc_050d2fb0f3c08ebf30282ebf4bd09f21 = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00R\06\00\00" }>, align 8
@alloc_43621ec290fff71992c756f306aef5db = private unnamed_addr constant <{ ptr, [16 x i8] }> <{ ptr @alloc_39176e7a73ac80368e8a9290543834d3, [16 x i8] c"\17\00\00\00\00\00\00\00\E9\02\00\00f\06\00\00" }>, align 8

; core::intrinsics::cold_path
; Function Attrs: cold nounwind nonlazybind
define internal void @_ZN4core10intrinsics9cold_path17h0a16cd045c993f36E() unnamed_addr #0 {
start:
  ret void
}

; core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
; Function Attrs: inlinehint nounwind nonlazybind
define internal void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %this, i64 %count, i64 %size) unnamed_addr #1 {
start:
  %0 = call { i64, i1 } @llvm.smul.with.overflow.i64(i64 %count, i64 %size)
  %_10.0 = extractvalue { i64, i1 } %0, 0
  %_10.1 = extractvalue { i64, i1 } %0, 1
  br i1 %_10.1, label %bb3, label %bb5

bb5:                                              ; preds = %start
  %self = ptrtoint ptr %this to i64
  %1 = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %self, i64 %_10.0)
  %_19.0 = extractvalue { i64, i1 } %1, 0
  %_19.1 = extractvalue { i64, i1 } %1, 1
  %_17 = icmp slt i64 %_10.0, 0
  %overflow = xor i1 %_19.1, %_17
  %_4 = xor i1 %overflow, true
  br i1 %_4, label %bb1, label %bb2

bb3:                                              ; preds = %start
  br label %bb2

bb2:                                              ; preds = %bb3, %bb5
; call core::panicking::panic_nounwind
  call void @_ZN4core9panicking14panic_nounwind17h2f7749cb358aa979E(ptr align 1 @alloc_47a9fcc54a70f4138700e5e5389aa60e, i64 93) #6
  unreachable

bb1:                                              ; preds = %bb5
  ret void
}

; llmlang_native::llmlang_source_e2ecd43f6b8ae3d9fc5c00ce0d4f23b2526f7cfb9dd315438bb1e631f14a615a
; Function Attrs: nounwind nonlazybind
define internal i64 @_ZN14llmlang_native79llmlang_source_e2ecd43f6b8ae3d9fc5c00ce0d4f23b2526f7cfb9dd315438bb1e631f14a615a17h4aa7ae49f5336ad5E(i32 %x, i32 %d, i32 %e, i1 zeroext %enabled, i1 zeroext %replace, ptr %out, ptr %count) unnamed_addr #2 {
start:
  %r = alloca [8 x i8], align 8
  %_0 = alloca [8 x i8], align 8
  %_75 = ptrtoint ptr %out to i64
  %_78 = and i64 %_75, 7
  %_79 = icmp eq i64 %_78, 0
  br i1 %_79, label %bb26, label %panic

bb26:                                             ; preds = %start
  store i64 1, ptr %out, align 8
  br i1 %enabled, label %bb3, label %bb1

panic:                                            ; preds = %start
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_75, ptr align 8 @alloc_0be4b699a69090670bf244cf52e84882) #6
  unreachable

bb1:                                              ; preds = %bb26
; call core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
  call void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %out, i64 1, i64 8) #7
  %_0.i10 = getelementptr inbounds i64, ptr %out, i64 1
  %_69 = ptrtoint ptr %_0.i10 to i64
  %_72 = and i64 %_69, 7
  %_73 = icmp eq i64 %_72, 0
  br i1 %_73, label %bb25, label %panic1

bb3:                                              ; preds = %bb26
; call llmlang_native::llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a1
  %q = call i64 @_ZN14llmlang_native79llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a117h879f1e1bfcc4cfceE(i32 %x, i32 %d, ptr %count) #7
  %_14 = icmp sge i64 %q, 4294967296
  br i1 %_14, label %bb5, label %bb6

bb25:                                             ; preds = %bb1
  store i64 2, ptr %_0.i10, align 8
  %0 = sext i32 %x to i64
  store i64 %0, ptr %_0, align 8
  br label %bb20

panic1:                                           ; preds = %bb1
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_69, ptr align 8 @alloc_639ef20f04c86ebc74636a7ea18d3222) #6
  unreachable

bb20:                                             ; preds = %bb5, %bb12, %bb18, %bb19, %bb25
  %1 = load i64, ptr %_0, align 8
  ret i64 %1

bb6:                                              ; preds = %bb3
; call core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
  call void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %out, i64 1, i64 8) #7
  %_0.i9 = getelementptr inbounds i64, ptr %out, i64 1
  %_63 = ptrtoint ptr %_0.i9 to i64
  %_66 = and i64 %_63, 7
  %_67 = icmp eq i64 %_66, 0
  br i1 %_67, label %bb24, label %panic2

bb5:                                              ; preds = %bb3
  store i64 %q, ptr %_0, align 8
  br label %bb20

bb24:                                             ; preds = %bb6
  store i64 3, ptr %_0.i9, align 8
; call core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
  call void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %out, i64 2, i64 8) #7
  %_0.i8 = getelementptr inbounds i64, ptr %out, i64 2
  %_57 = ptrtoint ptr %_0.i8 to i64
  %_60 = and i64 %_57, 7
  %_61 = icmp eq i64 %_60, 0
  br i1 %_61, label %bb23, label %panic3

panic2:                                           ; preds = %bb6
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_63, ptr align 8 @alloc_af014330c90fc7351705fd63c2237977) #6
  unreachable

bb23:                                             ; preds = %bb24
  store i64 %q, ptr %_0.i8, align 8
  br i1 %replace, label %bb9, label %bb10

panic3:                                           ; preds = %bb24
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_57, ptr align 8 @alloc_a8f851162c92c0c8164b727f02b2b801) #6
  unreachable

bb10:                                             ; preds = %bb23
; call llmlang_native::llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a1
  %2 = call i64 @_ZN14llmlang_native79llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a117h879f1e1bfcc4cfceE(i32 %x, i32 %d, ptr %count) #7
  store i64 %2, ptr %r, align 8
  br label %bb11

bb9:                                              ; preds = %bb23
; call llmlang_native::llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a1
  %3 = call i64 @_ZN14llmlang_native79llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a117h879f1e1bfcc4cfceE(i32 %x, i32 %e, ptr %count) #7
  store i64 %3, ptr %r, align 8
  br label %bb11

bb11:                                             ; preds = %bb9, %bb10
  %_27 = load i64, ptr %r, align 8
  %_26 = icmp sge i64 %_27, 4294967296
  br i1 %_26, label %bb12, label %bb13

bb13:                                             ; preds = %bb11
; call core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
  call void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %out, i64 3, i64 8) #7
  %_0.i7 = getelementptr inbounds i64, ptr %out, i64 3
  %_51 = ptrtoint ptr %_0.i7 to i64
  %_54 = and i64 %_51, 7
  %_55 = icmp eq i64 %_54, 0
  br i1 %_55, label %bb22, label %panic4

bb12:                                             ; preds = %bb11
  %4 = load i64, ptr %r, align 8
  store i64 %4, ptr %_0, align 8
  br label %bb20

bb22:                                             ; preds = %bb13
  store i64 4, ptr %_0.i7, align 8
  %_33 = load i64, ptr %r, align 8
; call core::ptr::mut_ptr::<impl *mut T>::offset::precondition_check
  call void @"_ZN4core3ptr7mut_ptr31_$LT$impl$u20$$BP$mut$u20$T$GT$6offset18precondition_check17h8dd141ef8915c4caE"(ptr %out, i64 4, i64 8) #7
  %_0.i = getelementptr inbounds i64, ptr %out, i64 4
  %_45 = ptrtoint ptr %_0.i to i64
  %_48 = and i64 %_45, 7
  %_49 = icmp eq i64 %_48, 0
  br i1 %_49, label %bb21, label %panic5

panic4:                                           ; preds = %bb13
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_51, ptr align 8 @alloc_2756ab3261d0c95ccb6e8fb795e213b3) #6
  unreachable

bb21:                                             ; preds = %bb22
  store i64 %_33, ptr %_0.i, align 8
  %_40 = load i64, ptr %r, align 8
  %5 = call { i64, i1 } @llvm.sadd.with.overflow.i64(i64 %q, i64 %_40)
  %_41.0 = extractvalue { i64, i1 } %5, 0
  %_41.1 = extractvalue { i64, i1 } %5, 1
  br i1 %_41.1, label %panic6, label %bb16

panic5:                                           ; preds = %bb22
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_45, ptr align 8 @alloc_ed5bf279834271a1813d091f3532f892) #6
  unreachable

bb16:                                             ; preds = %bb21
  %_42 = icmp slt i64 %_41.0, -2147483648
  br i1 %_42, label %bb18, label %bb17

panic6:                                           ; preds = %bb21
; call core::panicking::panic_const::panic_const_add_overflow
  call void @_ZN4core9panicking11panic_const24panic_const_add_overflow17h17a053e52271584fE(ptr align 8 @alloc_5c2756f1cb35920c9f4e008071215b34) #6
  unreachable

bb17:                                             ; preds = %bb16
  %_43 = icmp sgt i64 %_41.0, 2147483647
  br i1 %_43, label %bb18, label %bb19

bb18:                                             ; preds = %bb17, %bb16
  store i64 4294967297, ptr %_0, align 8
  br label %bb20

bb19:                                             ; preds = %bb17
  store i64 %_41.0, ptr %_0, align 8
  br label %bb20
}

; llmlang_native::llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a1
; Function Attrs: nounwind nonlazybind
define internal i64 @_ZN14llmlang_native79llmlang_source_746f9b48f53705a8fd0a0603559c2eee8c9939306f1152a44cd14835ed5724a117h879f1e1bfcc4cfceE(i32 %x, i32 %d, ptr %count) unnamed_addr #2 {
start:
  %_0 = alloca [8 x i8], align 8
  %0 = icmp eq i32 %d, 0
  br i1 %0, label %bb1, label %bb2

bb1:                                              ; preds = %start
  store i64 4294967296, ptr %_0, align 8
  br label %bb9

bb2:                                              ; preds = %start
  %1 = icmp eq i32 %x, -2147483648
  br i1 %1, label %bb3, label %bb5

bb9:                                              ; preds = %bb8, %bb4, %bb1
  %2 = load i64, ptr %_0, align 8
  ret i64 %2

bb3:                                              ; preds = %bb2
  %3 = icmp eq i32 %d, -1
  br i1 %3, label %bb4, label %bb5

bb5:                                              ; preds = %bb3, %bb2
  %_17 = ptrtoint ptr %count to i64
  %_20 = and i64 %_17, 7
  %_21 = icmp eq i64 %_20, 0
  br i1 %_21, label %bb11, label %panic

bb4:                                              ; preds = %bb3
  store i64 4294967297, ptr %_0, align 8
  br label %bb9

bb11:                                             ; preds = %bb5
  %4 = load i64, ptr %count, align 8
  %5 = call { i64, i1 } @llvm.uadd.with.overflow.i64(i64 %4, i64 1)
  %_4.0 = extractvalue { i64, i1 } %5, 0
  %_4.1 = extractvalue { i64, i1 } %5, 1
  br i1 %_4.1, label %panic1, label %bb6

panic:                                            ; preds = %bb5
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_17, ptr align 8 @alloc_050d2fb0f3c08ebf30282ebf4bd09f21) #6
  unreachable

bb6:                                              ; preds = %bb11
  %_11 = ptrtoint ptr %count to i64
  %_14 = and i64 %_11, 7
  %_15 = icmp eq i64 %_14, 0
  br i1 %_15, label %bb10, label %panic2

panic1:                                           ; preds = %bb11
; call core::panicking::panic_const::panic_const_add_overflow
  call void @_ZN4core9panicking11panic_const24panic_const_add_overflow17h17a053e52271584fE(ptr align 8 @alloc_050d2fb0f3c08ebf30282ebf4bd09f21) #6
  unreachable

bb10:                                             ; preds = %bb6
  store i64 %_4.0, ptr %count, align 8
  %_6 = icmp eq i32 %d, 0
  br i1 %_6, label %panic3, label %bb7

panic2:                                           ; preds = %bb6
; call core::panicking::panic_misaligned_pointer_dereference
  call void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64 8, i64 %_11, ptr align 8 @alloc_050d2fb0f3c08ebf30282ebf4bd09f21) #6
  unreachable

bb7:                                              ; preds = %bb10
  %_7 = icmp eq i32 %d, -1
  %_8 = icmp eq i32 %x, -2147483648
  %_9 = and i1 %_7, %_8
  br i1 %_9, label %panic4, label %bb8

panic3:                                           ; preds = %bb10
; call core::panicking::panic_const::panic_const_div_by_zero
  call void @_ZN4core9panicking11panic_const23panic_const_div_by_zero17hbdf06d0496e98425E(ptr align 8 @alloc_43621ec290fff71992c756f306aef5db) #6
  unreachable

bb8:                                              ; preds = %bb7
  %_5 = sdiv i32 %x, %d
  %6 = sext i32 %_5 to i64
  store i64 %6, ptr %_0, align 8
  br label %bb9

panic4:                                           ; preds = %bb7
; call core::panicking::panic_const::panic_const_div_overflow
  call void @_ZN4core9panicking11panic_const24panic_const_div_overflow17h90c4af89cb9c9a53E(ptr align 8 @alloc_43621ec290fff71992c756f306aef5db) #6
  unreachable
}

; Function Attrs: nounwind nonlazybind
define i64 @llmlang_c_subject(i32 %arg_0, i32 %arg_1, i32 %arg_2, i1 zeroext %arg_3, i1 zeroext %arg_4, ptr %arg_5, ptr %arg_6) unnamed_addr #2 {
start:
; call llmlang_native::llmlang_source_e2ecd43f6b8ae3d9fc5c00ce0d4f23b2526f7cfb9dd315438bb1e631f14a615a
  %_0 = call i64 @_ZN14llmlang_native79llmlang_source_e2ecd43f6b8ae3d9fc5c00ce0d4f23b2526f7cfb9dd315438bb1e631f14a615a17h4aa7ae49f5336ad5E(i32 %arg_0, i32 %arg_1, i32 %arg_2, i1 zeroext %arg_3, i1 zeroext %arg_4, ptr %arg_5, ptr %arg_6) #7
  ret i64 %_0
}

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare { i64, i1 } @llvm.smul.with.overflow.i64(i64, i64) #3

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare { i64, i1 } @llvm.uadd.with.overflow.i64(i64, i64) #3

; core::panicking::panic_nounwind
; Function Attrs: cold noinline noreturn nounwind nonlazybind
declare void @_ZN4core9panicking14panic_nounwind17h2f7749cb358aa979E(ptr align 1, i64) unnamed_addr #4

; core::panicking::panic_misaligned_pointer_dereference
; Function Attrs: cold minsize noinline noreturn nounwind nonlazybind optsize
declare void @_ZN4core9panicking36panic_misaligned_pointer_dereference17h73c3197da2ebc8e8E(i64, i64, ptr align 8) unnamed_addr #5

; Function Attrs: nocallback nofree nosync nounwind speculatable willreturn memory(none)
declare { i64, i1 } @llvm.sadd.with.overflow.i64(i64, i64) #3

; core::panicking::panic_const::panic_const_add_overflow
; Function Attrs: cold noinline noreturn nounwind nonlazybind
declare void @_ZN4core9panicking11panic_const24panic_const_add_overflow17h17a053e52271584fE(ptr align 8) unnamed_addr #4

; core::panicking::panic_const::panic_const_div_by_zero
; Function Attrs: cold noinline noreturn nounwind nonlazybind
declare void @_ZN4core9panicking11panic_const23panic_const_div_by_zero17hbdf06d0496e98425E(ptr align 8) unnamed_addr #4

; core::panicking::panic_const::panic_const_div_overflow
; Function Attrs: cold noinline noreturn nounwind nonlazybind
declare void @_ZN4core9panicking11panic_const24panic_const_div_overflow17h90c4af89cb9c9a53E(ptr align 8) unnamed_addr #4

attributes #0 = { cold nounwind nonlazybind "probe-stack"="inline-asm" "target-cpu"="x86-64" }
attributes #1 = { inlinehint nounwind nonlazybind "probe-stack"="inline-asm" "target-cpu"="x86-64" }
attributes #2 = { nounwind nonlazybind "probe-stack"="inline-asm" "target-cpu"="x86-64" }
attributes #3 = { nocallback nofree nosync nounwind speculatable willreturn memory(none) }
attributes #4 = { cold noinline noreturn nounwind nonlazybind "probe-stack"="inline-asm" "target-cpu"="x86-64" }
attributes #5 = { cold minsize noinline noreturn nounwind nonlazybind optsize "probe-stack"="inline-asm" "target-cpu"="x86-64" }
attributes #6 = { noreturn nounwind }
attributes #7 = { nounwind }

!llvm.module.flags = !{!0, !1}
!llvm.ident = !{!2}

!0 = !{i32 8, !"PIC Level", i32 2}
!1 = !{i32 2, !"RtLibUseGOT", i32 1}
!2 = !{!"rustc version 1.85.1 (4eb161250 2025-03-15)"}
