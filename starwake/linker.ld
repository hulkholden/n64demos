ENTRY(entrypoint)
SECTIONS {
    . = 0xffffffff80000400;
    .text : { *(.text .text.*) }
    .rodata : { *(.rodata .rodata.*) }
    .data : { *(.data .data.* .sdata .sdata.*) }
    .bss : { *(.bss .bss.* .sbss .sbss.*) }
    ASSERT(. <= 0xffffffff80100000, "Program overlaps RDP command list")
    /DISCARD/ : { *(.MIPS.* .comment .pdr .reginfo .got) }
}
