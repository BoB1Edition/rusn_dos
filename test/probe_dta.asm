.model tiny
.code
org 100h

start:
    ; Set DTA to PSP:0080 (default), but use explicit buffer in our data
    mov dx, offset dta_buf
    mov ah, 1Ah
    int 21h

    ; FindFirst("*.*", attr=0)
    mov dx, offset mask_all
    xor cx, cx
    mov ah, 4Eh
    int 21h
    jc fail

    ; dump 43 bytes of DTA as hex
    mov si, offset dta_buf
    mov cx, 43
    call dump_bytes

    ; FindNext
    mov ah, 4Fh
    int 21h
    jc done

    mov si, offset dta_buf
    mov cx, 43
    call dump_bytes

done:
    mov ax, 4C00h
    int 21h

fail:
    mov dx, offset msg_fail
    mov ah, 09h
    int 21h
    mov ax, 4C01h
    int 21h

; dump CX bytes from DS:SI as hex + spaces, then CRLF
dump_bytes proc
    push ax
    push bx
    push cx
    push dx
@@l:
    lodsb
    mov bl, al
    shr al, 4
    call hex_nibble
    mov dl, al
    mov ah, 02h
    int 21h
    mov al, bl
    and al, 0Fh
    call hex_nibble
    mov dl, al
    mov ah, 02h
    int 21h
    mov dl, ' '
    mov ah, 02h
    int 21h
    loop @@l
    mov dl, 0Dh
    mov ah, 02h
    int 21h
    mov dl, 0Ah
    mov ah, 02h
    int 21h
    pop dx
    pop cx
    pop bx
    pop ax
    ret
dump_bytes endp

hex_nibble proc
    and al, 0Fh
    cmp al, 9
    jbe @@digit
    add al, 'A' - 10
    ret
@@digit:
    add al, '0'
    ret
hex_nibble endp

mask_all db '*.*',0
msg_fail db 'FAIL$'
dta_buf db 43 dup(0)

end start