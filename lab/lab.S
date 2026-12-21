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
 .globl f_eor3_1_128
f_eor3_1_128:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_2_128
f_eor3_2_128:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_3_128
f_eor3_3_128:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_4_128
f_eor3_4_128:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_5_128
f_eor3_5_128:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 .globl f_eor3_7_128
f_eor3_7_128:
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
 .globl f_eor3_1_192
f_eor3_1_192:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_2_192
f_eor3_2_192:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_3_192
f_eor3_3_192:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 .globl f_eor3_4_192
f_eor3_4_192:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_5_192
f_eor3_5_192:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_7_192
f_eor3_7_192:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 .globl f_eor3_1_256
f_eor3_1_256:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #32]
 ldr q3, [x8, #32]
 cmp x2, #49
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #48]
 ldr q3, [x8, #48]
 cmp x2, #65
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #64]
 ldr q3, [x8, #64]
 cmp x2, #81
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #80]
 ldr q3, [x8, #80]
 cmp x2, #97
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #96]
 ldr q3, [x8, #96]
 cmp x2, #113
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #112]
 ldr q3, [x8, #112]
 cmp x2, #129
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #128]
 ldr q3, [x8, #128]
 cmp x2, #145
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #144]
 ldr q3, [x8, #144]
 cmp x2, #161
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #160]
 ldr q3, [x8, #160]
 cmp x2, #177
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #176]
 ldr q3, [x8, #176]
 cmp x2, #193
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #192]
 ldr q3, [x8, #192]
 cmp x2, #209
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #208]
 ldr q3, [x8, #208]
 cmp x2, #225
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
 b.lo 9f
 ldr q2, [x1, #224]
 ldr q3, [x8, #224]
 cmp x2, #241
 pmull v4.1q, v2.1d, v3.1d
 pmull2 v2.1q, v2.2d, v3.2d
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_2_256
f_eor3_2_256:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_3_256
f_eor3_3_256:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_4_256
f_eor3_4_256:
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_5_256
f_eor3_5_256:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
 .globl f_eor3_7_256
f_eor3_7_256:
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
 eor3 v0.16b, v0.16b, v4.16b, v2.16b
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
 eor3 v1.16b, v1.16b, v4.16b, v2.16b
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
