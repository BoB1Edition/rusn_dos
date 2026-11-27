.model tiny
.code
org 100h

start:
    mov  dx, offset dta
    mov  ah, 1Ah
    int  21h
    mov  bp, offset mask_tab

@@mask:
    mov  si, [bp]
    or   si, si
    jz   @@finish
    mov  cx, [bp+2]
    add  bp, 4
    mov  search_attr, cx

    mov  dx, offset lbl_m
    call emit_str
    mov  dx, si
    call emit_str
    mov  dx, offset lbl_a
    call emit_str
    mov  ax, search_attr
    call emit_hex8
    call crlf

    mov  dx, si
    mov  cx, search_attr
    mov  ah, 4Eh
    int  21h
    jc   @@fail

@@row:
    call dump_dta
    mov  ah, 4Fh
    int  21h
    jnc  @@row
    jmp  @@mask

@@fail:
    mov  dx, offset lbl_err
    call emit_str
    call emit_hex16
    call crlf
    jmp  @@mask

@@finish:
    mov  dx, offset out_name
    xor  cx, cx
    mov  ah, 3Ch
    int  21h
    jc   @@exit
    mov  bx, ax
    mov  dx, offset out_buf
    mov  cx, out_ptr
    mov  ah, 40h
    int  21h
    mov  ah, 3Eh
    int  21h
@@exit:
    mov  ax, 4C00h
    int  21h

; --- вывод 43 байт DTA в hex ---
dump_dta proc
    push si
    push cx
    mov  si, offset dta
    mov  cx, 43
@@l:
    lodsb
    call emit_hex8
    mov  al, ' '
    call emit
    loop @@l
    call crlf
    pop  cx
    pop  si
    ret
dump_dta endp

emit proc              ; AL = символ
    push bx
    mov  bx, out_ptr
    mov  out_buf[bx], al
    inc  bx
    mov  out_ptr, bx
    pop  bx
    ret
emit endp

emit_hex8 proc         ; AL = байт
    push ax
    push cx
    mov  ah, al
    mov  cl, 4
    shr  al, cl
    call nibble
    call emit
    mov  al, ah
    call nibble
    call emit
    pop  cx
    pop  ax
    ret
emit_hex8 endp

emit_hex16 proc        ; AX = слово
    push ax
    mov  al, ah
    call emit_hex8
    pop  ax
    call emit_hex8
    ret
emit_hex16 endp

nibble proc
    and  al, 0Fh
    cmp  al, 9
    jbe  @@d
    add  al, 'A'-10
    ret
@@d:
    add  al, '0'
    ret
nibble endp

emit_str proc          ; DS:DX -> строка с '$'
    push si
    mov  si, dx
@@l:
    lodsb
    cmp  al, '$'
    je   @@e
    call emit
    jmp  @@l
@@e:
    pop  si
    ret
emit_str endp

crlf proc
    mov  al, 13
    call emit
    mov  al, 10
    call emit
    ret
crlf endp

search_attr dw 0
out_ptr     dw 0
out_name    db 'PROBE.OUT',0
lbl_m       db 'M=$'
lbl_a       db ' A=$'
lbl_err     db 'ERR AX=$'

m_all   db '*.*',0,'$'
m_star  db '*',0,'$'
m_txt   db '*.TXT',0,'$'
m_q     db '???.*',0,'$'
m_read  db 'READ*',0,'$'
m_dot   db '*.',0,'$'

mask_tab dw m_all,0, m_star,0, m_txt,0, m_q,0, m_read,0, m_dot,0, m_all,10h, 0

dta     db 43 dup(0)
out_buf db 4096 dup(0)

end start