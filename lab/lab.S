.arch armv8.2-a+crc+aes+sha3
.text
 .p2align 6
 .globl f_now_128
f_now_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_128
f_ab_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_abseq_128
f_abseq_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_serial_128
f_serial_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_now_noexit_128
f_now_noexit_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_noexit_128
f_ab_noexit_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_now_128
f_pair_now_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_ab_128
f_pair_ab_128:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_now_192
f_now_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_192
f_ab_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_abseq_192
f_abseq_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_serial_192
f_serial_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_now_noexit_192
f_now_noexit_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_noexit_192
f_ab_noexit_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_now_192
f_pair_now_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #112]
 ldp q3, q7, [x8, #112]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #144]
 ldp q3, q7, [x8, #144]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_ab_192
f_pair_ab_192:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #112]
 ldp q3, q7, [x8, #112]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #144]
 ldp q3, q7, [x8, #144]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_now_256
f_now_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 cmp x2, #193
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 cmp x2, #225
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_256
f_ab_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 cmp x2, #193
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 cmp x2, #225
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_abseq_256
f_abseq_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 cmp x2, #193
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 cmp x2, #225
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_serial_256
f_serial_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 cmp x2, #33
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 cmp x2, #193
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 cmp x2, #225
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v0.16b, v0.16b, v2.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_now_noexit_256
f_now_noexit_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v0.16b, v0.16b, v2.16b
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor v2.16b, v2.16b, v4.16b
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_ab_noexit_256
f_ab_noexit_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldr q2, [x1, #16]
 ldr q3, [x8, #16]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_now_256
f_pair_now_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #112]
 ldp q3, q7, [x8, #112]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #144]
 ldp q3, q7, [x8, #144]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #176]
 ldp q3, q7, [x8, #176]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #208]
 ldp q3, q7, [x8, #208]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 pmull v5.1q, v6.1d, v7.1d
 pmull2 v6.1q, v6.2d, v7.2d
 eor v2.16b, v2.16b, v4.16b
 eor v6.16b, v6.16b, v5.16b
 eor v0.16b, v0.16b, v2.16b
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_pair_ab_256
f_pair_ab_256:
 sub x9, x2, #16
 add x8, x3, #16
 cmp x2, #65
 ldr q1, [x1, x9]
 ldr q5, [x3]
 and v1.16b, v5.16b, v1.16b
 movi v0.2d, #0
 ldp q2, q6, [x1, #16]
 ldp q3, q7, [x8, #16]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #48]
 ldp q3, q7, [x8, #48]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #80]
 ldp q3, q7, [x8, #80]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #112]
 ldp q3, q7, [x8, #112]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #144]
 ldp q3, q7, [x8, #144]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #176]
 ldp q3, q7, [x8, #176]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
 ldp q2, q6, [x1, #208]
 ldp q3, q7, [x8, #208]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v2.1q, v2.2d, v3.2d
 eor v1.16b, v1.16b, v2.16b
 pmull v4.1q, v6.1d, v7.1d
 eor v0.16b, v0.16b, v4.16b
 pmull2 v6.1q, v6.2d, v7.2d
 eor v1.16b, v1.16b, v6.16b
 b.lo 9f
9:
 mvn w9, w0
 ldr q2, [x1]
 ldr q4, [x8]
 fmov d3, x9
 eor v3.8b, v2.8b, v3.8b
 pmull2 v2.1q, v2.2d, v4.2d
 pmull v3.1q, v3.1d, v4.1d
 eor v2.16b, v2.16b, v3.16b
 eor v0.16b, v0.16b, v2.16b
 eor v0.16b, v1.16b, v0.16b
 fmov x9, d0
 mov x8, v0.d[1]
 crc32x w9, wzr, x9
 crc32x w8, w9, x8
 mvn w0, w8
 ret
 .p2align 6
 .globl f_accepted_256
f_accepted_256:
	cmp	x2, #255
 b.vs 9f
	mvn	w8, w0
	mov	x9, #62322
	fmov	d0, x8
	mov	x8, #59520
	movk	x9, #59534, lsl #16
	ldp	q1, q16, [x1]
	movk	x8, #19071, lsl #16
	movk	x9, #1, lsl #32
	movk	x8, #1, lsl #32
	ldp	q7, q5, [x1, #32]
	dup	v3.2d, x8
	eor	v17.16b, v1.16b, v0.16b
	ldp	q4, q2, [x1, #64]
	ldp	q1, q0, [x1, #96]
	fmov	d6, x9
	add	x8, x1, #128
	pmull	v18.1q, v17.1d, v6.1d
	ldp	q19, q20, [x8]
	pmull	v21.1q, v16.1d, v6.1d
	ldp	q24, q25, [x8, #32]
	pmull	v22.1q, v7.1d, v6.1d
	sub	x9, x2, #256
	sub	x2, x2, #128
	pmull	v23.1q, v5.1d, v6.1d
	cmp	x9, #127
	pmull	v26.1q, v4.1d, v6.1d
	eor	v18.16b, v19.16b, v18.16b
	eor	v19.16b, v20.16b, v21.16b
	eor	v20.16b, v24.16b, v22.16b
	ldp	q22, q24, [x8, #64]
	eor	v21.16b, v25.16b, v23.16b
	pmull	v23.1q, v2.1d, v6.1d
	pmull2	v17.1q, v17.2d, v3.2d
	eor	v22.16b, v22.16b, v26.16b
	pmull	v25.1q, v1.1d, v6.1d
	pmull	v26.1q, v0.1d, v6.1d
	eor	v23.16b, v24.16b, v23.16b
	ldp	q24, q27, [x8, #96]
	pmull2	v16.1q, v16.2d, v3.2d
	eor	v17.16b, v18.16b, v17.16b
	add	x8, x8, #128
	pmull2	v7.1q, v7.2d, v3.2d
	pmull2	v5.1q, v5.2d, v3.2d
	eor	v18.16b, v24.16b, v25.16b
	eor	v24.16b, v27.16b, v26.16b
	pmull2	v4.1q, v4.2d, v3.2d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v16.16b, v19.16b, v16.16b
	pmull2	v1.1q, v1.2d, v3.2d
	eor	v7.16b, v20.16b, v7.16b
	pmull2	v0.1q, v0.2d, v3.2d
	eor	v5.16b, v21.16b, v5.16b
	eor	v4.16b, v22.16b, v4.16b
	eor	v2.16b, v23.16b, v2.16b
	eor	v1.16b, v18.16b, v1.16b
	eor	v0.16b, v24.16b, v0.16b
 b.vs 9f
	mov	x9, #5526
	mov	x10, #11220
	movk	x9, #50916, lsl #16
	movk	x10, #21572, lsl #16
	movk	x9, #1, lsl #32
	movk	x10, #1, lsl #32
	fmov	d3, x10
	dup	v6.2d, x9
	subs	x9, x2, #192
	pmull	v18.1q, v17.1d, v3.1d
	pmull	v19.1q, v16.1d, v3.1d
	pmull	v20.1q, v7.1d, v3.1d
	pmull	v21.1q, v5.1d, v3.1d
	pmull2	v3.1q, v17.2d, v6.2d
	pmull2	v16.1q, v16.2d, v6.2d
	pmull2	v7.1q, v7.2d, v6.2d
	pmull2	v5.1q, v5.2d, v6.2d
	eor3	v3.16b, v4.16b, v18.16b, v3.16b
	eor3	v2.16b, v2.16b, v19.16b, v16.16b
	eor3	v1.16b, v1.16b, v20.16b, v7.16b
	eor3	v0.16b, v0.16b, v21.16b, v5.16b
 b.vs 9f
	sub	x9, x2, #128
	mov	x10, #25446
	mov	x11, #1450
	movk	x10, #23124, lsl #16
	movk	x11, #61914, lsl #16
	movk	x10, #1, lsl #32
	fmov	d5, x11
	dup	v4.2d, x10
	subs	x10, x9, #32
	pmull	v6.1q, v3.1d, v5.1d
	pmull	v5.1q, v2.1d, v5.1d
	pmull2	v3.1q, v3.2d, v4.2d
	pmull2	v2.1q, v2.2d, v4.2d
	eor3	v1.16b, v1.16b, v6.16b, v3.16b
	eor3	v0.16b, v0.16b, v5.16b, v2.16b
 b.vs 9f
	mov	x10, #38864
	mov	w11, #158
	cmp	x9, #15
	movk	x10, #29977, lsl #16
	movk	w11, #52394, lsl #16
	movk	x10, #1, lsl #32
	dup	v2.2d, x11
	fmov	d3, x10
	pmull	v3.1q, v1.1d, v3.1d
	pmull2	v1.1q, v1.2d, v2.2d
	eor3	v0.16b, v0.16b, v3.16b, v1.16b
 b.vs 9f
	fmov	x11, d0
	mov	x10, v0.d[1]
	crc32x	w11, wzr, x11
	crc32x	w10, w11, x10
	mvn	w0, w10
9: ret
 .p2align 4
 .globl r_direct
r_direct:
	cmp	x2, #257
	b.hs	.Lr_direct9_15
	sub	x9, x2, #16
	nop
	ubfiz	x11, x2, #9, #4
	ubfiz	x8, x9, #5, #4
	mov	x10, x3
	cmp	x2, #65
	ldp	q2, q1, [x1, #16]
	sub	x8, x8, x9, lsr #4
	add	x8, x10, x8, lsl #4
	add	x10, x10, x11
	ldr	q5, [x10, #496]
	ldp	q3, q0, [x8, #272]
	pmull	v4.1q, v1.1d, v0.1d
	pmull2	v0.1q, v1.2d, v0.2d
	ldr	q1, [x1, x9]
	pmull	v6.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	and	v1.16b, v5.16b, v1.16b
	eor	v3.16b, v0.16b, v4.16b
	eor	v0.16b, v2.16b, v6.16b
	eor	v1.16b, v1.16b, v3.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #48]
	ldr	q3, [x8, #304]
	cmp	x2, #81
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #64]
	ldr	q3, [x8, #320]
	cmp	x2, #97
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #80]
	ldr	q3, [x8, #336]
	cmp	x2, #113
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #96]
	ldr	q3, [x8, #352]
	cmp	x2, #129
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #112]
	ldr	q3, [x8, #368]
	cmp	x2, #145
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #128]
	ldr	q3, [x8, #384]
	cmp	x2, #161
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #144]
	ldr	q3, [x8, #400]
	cmp	x2, #177
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #160]
	ldr	q3, [x8, #416]
	cmp	x2, #193
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #176]
	ldr	q3, [x8, #432]
	cmp	x2, #209
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #192]
	ldr	q3, [x8, #448]
	cmp	x2, #225
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #208]
	ldr	q3, [x8, #464]
	cmp	x2, #241
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_direct9_14
	ldr	q2, [x1, #224]
	ldr	q3, [x8, #480]
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
.Lr_direct9_14:
	mvn	w9, w0
	ldr	q2, [x1]
	ldr	q4, [x8, #256]
	fmov	d3, x9
	eor	v3.8b, v2.8b, v3.8b
	pmull2	v2.1q, v2.2d, v4.2d
	pmull	v3.1q, v3.1d, v4.1d
	eor	v2.16b, v2.16b, v3.16b
	eor	v0.16b, v0.16b, v2.16b
	eor	v0.16b, v1.16b, v0.16b
	fmov	x9, d0
	mov	x8, v0.d[1]
	crc32x	w9, wzr, x9
	crc32x	w8, w9, x8
	mvn	w0, w8
	ret
.Lr_direct9_15:
	cmp	x2, #1024
	b.hs	.Lr_direct9_17
	ret
.Lr_direct9_17:
	cmp	x2, #1, lsl #12
	b.hs	.Lr_direct9_19
	ret
.Lr_direct9_19:
	ret
 .p2align 6
 .globl r_align
r_align:
	cmp	x2, #257
	b.hs	.Lr_align9_15
	sub	x9, x2, #16
	nop
	ubfiz	x11, x2, #9, #4
	ubfiz	x8, x9, #5, #4
	mov	x10, x3
	cmp	x2, #65
	ldp	q2, q1, [x1, #16]
	sub	x8, x8, x9, lsr #4
	add	x8, x10, x8, lsl #4
	add	x10, x10, x11
	ldr	q5, [x10, #496]
	ldp	q3, q0, [x8, #272]
	pmull	v4.1q, v1.1d, v0.1d
	pmull2	v0.1q, v1.2d, v0.2d
	ldr	q1, [x1, x9]
	pmull	v6.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	and	v1.16b, v5.16b, v1.16b
	eor	v3.16b, v0.16b, v4.16b
	eor	v0.16b, v2.16b, v6.16b
	eor	v1.16b, v1.16b, v3.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #48]
	ldr	q3, [x8, #304]
	cmp	x2, #81
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #64]
	ldr	q3, [x8, #320]
	cmp	x2, #97
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #80]
	ldr	q3, [x8, #336]
	cmp	x2, #113
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #96]
	ldr	q3, [x8, #352]
	cmp	x2, #129
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #112]
	ldr	q3, [x8, #368]
	cmp	x2, #145
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #128]
	ldr	q3, [x8, #384]
	cmp	x2, #161
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #144]
	ldr	q3, [x8, #400]
	cmp	x2, #177
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #160]
	ldr	q3, [x8, #416]
	cmp	x2, #193
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #176]
	ldr	q3, [x8, #432]
	cmp	x2, #209
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #192]
	ldr	q3, [x8, #448]
	cmp	x2, #225
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #208]
	ldr	q3, [x8, #464]
	cmp	x2, #241
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_align9_14
	ldr	q2, [x1, #224]
	ldr	q3, [x8, #480]
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
.Lr_align9_14:
	mvn	w9, w0
	ldr	q2, [x1]
	ldr	q4, [x8, #256]
	fmov	d3, x9
	eor	v3.8b, v2.8b, v3.8b
	pmull2	v2.1q, v2.2d, v4.2d
	pmull	v3.1q, v3.1d, v4.1d
	eor	v2.16b, v2.16b, v3.16b
	eor	v0.16b, v0.16b, v2.16b
	eor	v0.16b, v1.16b, v0.16b
	fmov	x9, d0
	mov	x8, v0.d[1]
	crc32x	w9, wzr, x9
	crc32x	w8, w9, x8
	mvn	w0, w8
	ret
.Lr_align9_15:
	cmp	x2, #1024
	b.hs	.Lr_align9_17
	ret
.Lr_align9_17:
	cmp	x2, #1, lsl #12
	b.hs	.Lr_align9_19
	ret
.Lr_align9_19:
	ret
 .p2align 4
 .globl r_addr
r_addr:
	cmp	x2, #257
	b.hs	.Lr_addr9_15
	sub	x9, x2, #16
	nop
	ubfiz	x11, x2, #9, #4
	and	x12, x2, #0xfffffffffffffff0
	mov	x10, x3
	cmp	x2, #65
	ldp	q2, q1, [x1, #16]
	sub	x8, x11, x12
	add	x8, x10, x8
	add	x8, x8, #16
	add	x10, x10, x11
	ldr	q5, [x10, #496]
	ldp	q3, q0, [x8, #272]
	pmull	v4.1q, v1.1d, v0.1d
	pmull2	v0.1q, v1.2d, v0.2d
	ldr	q1, [x1, x9]
	pmull	v6.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	and	v1.16b, v5.16b, v1.16b
	eor	v3.16b, v0.16b, v4.16b
	eor	v0.16b, v2.16b, v6.16b
	eor	v1.16b, v1.16b, v3.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #48]
	ldr	q3, [x8, #304]
	cmp	x2, #81
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #64]
	ldr	q3, [x8, #320]
	cmp	x2, #97
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #80]
	ldr	q3, [x8, #336]
	cmp	x2, #113
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #96]
	ldr	q3, [x8, #352]
	cmp	x2, #129
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #112]
	ldr	q3, [x8, #368]
	cmp	x2, #145
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #128]
	ldr	q3, [x8, #384]
	cmp	x2, #161
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #144]
	ldr	q3, [x8, #400]
	cmp	x2, #177
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #160]
	ldr	q3, [x8, #416]
	cmp	x2, #193
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #176]
	ldr	q3, [x8, #432]
	cmp	x2, #209
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #192]
	ldr	q3, [x8, #448]
	cmp	x2, #225
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #208]
	ldr	q3, [x8, #464]
	cmp	x2, #241
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v4.16b, v2.16b
	eor	v0.16b, v2.16b, v0.16b
	b.lo	.Lr_addr9_14
	ldr	q2, [x1, #224]
	ldr	q3, [x8, #480]
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v2.16b, v2.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
.Lr_addr9_14:
	mvn	w9, w0
	ldr	q2, [x1]
	ldr	q4, [x8, #256]
	fmov	d3, x9
	eor	v3.8b, v2.8b, v3.8b
	pmull2	v2.1q, v2.2d, v4.2d
	pmull	v3.1q, v3.1d, v4.1d
	eor	v2.16b, v2.16b, v3.16b
	eor	v0.16b, v0.16b, v2.16b
	eor	v0.16b, v1.16b, v0.16b
	fmov	x9, d0
	mov	x8, v0.d[1]
	crc32x	w9, wzr, x9
	crc32x	w8, w9, x8
	mvn	w0, w8
	ret
.Lr_addr9_15:
	cmp	x2, #1024
	b.hs	.Lr_addr9_17
	ret
.Lr_addr9_17:
	cmp	x2, #1, lsl #12
	b.hs	.Lr_addr9_19
	ret
.Lr_addr9_19:
	ret
 .p2align 4
 .globl r_ab
r_ab:
	cmp	x2, #257
	b.hs	.Lr_ab9_15
	sub	x9, x2, #16
	nop
	ubfiz	x11, x2, #9, #4
	ubfiz	x8, x9, #5, #4
	mov	x10, x3
	cmp	x2, #65
	ldp	q2, q1, [x1, #16]
	sub	x8, x8, x9, lsr #4
	add	x8, x10, x8, lsl #4
	add	x10, x10, x11
	ldr	q5, [x10, #496]
	ldp	q3, q0, [x8, #272]
	pmull	v4.1q, v1.1d, v0.1d
	pmull2	v0.1q, v1.2d, v0.2d
	ldr	q1, [x1, x9]
	pmull	v6.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	and	v1.16b, v5.16b, v1.16b
	eor	v3.16b, v0.16b, v4.16b
	eor	v0.16b, v2.16b, v6.16b
	eor	v1.16b, v1.16b, v3.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #48]
	ldr	q3, [x8, #304]
	cmp	x2, #81
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #64]
	ldr	q3, [x8, #320]
	cmp	x2, #97
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #80]
	ldr	q3, [x8, #336]
	cmp	x2, #113
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #96]
	ldr	q3, [x8, #352]
	cmp	x2, #129
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #112]
	ldr	q3, [x8, #368]
	cmp	x2, #145
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #128]
	ldr	q3, [x8, #384]
	cmp	x2, #161
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #144]
	ldr	q3, [x8, #400]
	cmp	x2, #177
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #160]
	ldr	q3, [x8, #416]
	cmp	x2, #193
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #176]
	ldr	q3, [x8, #432]
	cmp	x2, #209
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #192]
	ldr	q3, [x8, #448]
	cmp	x2, #225
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #208]
	ldr	q3, [x8, #464]
	cmp	x2, #241
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab9_14
	ldr	q2, [x1, #224]
	ldr	q3, [x8, #480]
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
.Lr_ab9_14:
	mvn	w9, w0
	ldr	q2, [x1]
	ldr	q4, [x8, #256]
	fmov	d3, x9
	eor	v3.8b, v2.8b, v3.8b
	pmull2	v2.1q, v2.2d, v4.2d
	pmull	v3.1q, v3.1d, v4.1d
	eor	v2.16b, v2.16b, v3.16b
	eor	v0.16b, v0.16b, v2.16b
	eor	v0.16b, v1.16b, v0.16b
	fmov	x9, d0
	mov	x8, v0.d[1]
	crc32x	w9, wzr, x9
	crc32x	w8, w9, x8
	mvn	w0, w8
	ret
.Lr_ab9_15:
	cmp	x2, #1024
	b.hs	.Lr_ab9_17
	ret
.Lr_ab9_17:
	cmp	x2, #1, lsl #12
	b.hs	.Lr_ab9_19
	ret
.Lr_ab9_19:
	ret
 .p2align 4
 .globl r_ab_addr
r_ab_addr:
	cmp	x2, #257
	b.hs	.Lr_ab_addr9_15
	sub	x9, x2, #16
	nop
	ubfiz	x11, x2, #9, #4
	and	x12, x2, #0xfffffffffffffff0
	mov	x10, x3
	cmp	x2, #65
	ldp	q2, q1, [x1, #16]
	sub	x8, x11, x12
	add	x8, x10, x8
	add	x8, x8, #16
	add	x10, x10, x11
	ldr	q5, [x10, #496]
	ldp	q3, q0, [x8, #272]
	pmull	v4.1q, v1.1d, v0.1d
	pmull2	v0.1q, v1.2d, v0.2d
	ldr	q1, [x1, x9]
	pmull	v6.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	and	v1.16b, v5.16b, v1.16b
	eor	v3.16b, v0.16b, v4.16b
	eor	v0.16b, v2.16b, v6.16b
	eor	v1.16b, v1.16b, v3.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #48]
	ldr	q3, [x8, #304]
	cmp	x2, #81
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #64]
	ldr	q3, [x8, #320]
	cmp	x2, #97
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #80]
	ldr	q3, [x8, #336]
	cmp	x2, #113
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #96]
	ldr	q3, [x8, #352]
	cmp	x2, #129
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #112]
	ldr	q3, [x8, #368]
	cmp	x2, #145
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #128]
	ldr	q3, [x8, #384]
	cmp	x2, #161
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #144]
	ldr	q3, [x8, #400]
	cmp	x2, #177
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #160]
	ldr	q3, [x8, #416]
	cmp	x2, #193
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #176]
	ldr	q3, [x8, #432]
	cmp	x2, #209
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #192]
	ldr	q3, [x8, #448]
	cmp	x2, #225
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #208]
	ldr	q3, [x8, #464]
	cmp	x2, #241
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
	b.lo	.Lr_ab_addr9_14
	ldr	q2, [x1, #224]
	ldr	q3, [x8, #480]
	pmull	v4.1q, v2.1d, v3.1d
	pmull2	v2.1q, v2.2d, v3.2d
	eor	v0.16b, v0.16b, v4.16b
	eor	v1.16b, v1.16b, v2.16b
.Lr_ab_addr9_14:
	mvn	w9, w0
	ldr	q2, [x1]
	ldr	q4, [x8, #256]
	fmov	d3, x9
	eor	v3.8b, v2.8b, v3.8b
	pmull2	v2.1q, v2.2d, v4.2d
	pmull	v3.1q, v3.1d, v4.1d
	eor	v2.16b, v2.16b, v3.16b
	eor	v0.16b, v0.16b, v2.16b
	eor	v0.16b, v1.16b, v0.16b
	fmov	x9, d0
	mov	x8, v0.d[1]
	crc32x	w9, wzr, x9
	crc32x	w8, w9, x8
	mvn	w0, w8
	ret
.Lr_ab_addr9_15:
	cmp	x2, #1024
	b.hs	.Lr_ab_addr9_17
	ret
.Lr_ab_addr9_17:
	cmp	x2, #1, lsl #12
	b.hs	.Lr_ab_addr9_19
	ret
.Lr_ab_addr9_19:
	ret
