; probe_dt2.asm — TASM COM. Результат пишет в PROBE2.OUT
.model tiny
.code
org 100h

start:
    mov  dx, offset dta
    mov  ah, 1Ah
    int  21h

    ; создать HIDDEN.TXT и выставить атрибут hidden
    mov  dx, offset f_hid
    xor  cx, cx
    mov  ah, 3Ch
    int  21h
    jc   @@s1
    mov  bx, ax
    mov  ah, 3Eh
    int  21h
    mov  dx, offset f_hid
    mov  cx, 0002h
    mov  ax, 4301h
    int  21h
@@s1:
    mov  dx, offset m_hid
    xor  cx, cx
    call do_find            ; hidden при attr=00 -> ожидаем ERR

    mov  dx, offset m_hid
    mov  cx, 0002h
    call do_find            ; hidden при attr=02 -> строка с AA=02

    mov  dx, offset m_all
    mov  cx, 0002h
    call do_find            ; *.* + hidden

    mov  dx, offset m_long
    xor  cx, cx
    call do_find            ; LONG*  -> какое короткое имя?

    mov  dx, offset m_tilde
    xor  cx, cx
    call do_find            ; *~1*   -> есть ли алиасы ~N

    mov  dx, offset m_dir
    mov  cx, 0010h
    call do_find            ; DIR1\*.* -> "." ".." и их размеры

    mov  dx, offset m_slash
    mov  cx, 0010h
    call do_find            ; DIR1\  (завершающий слэш)

    mov  dx, offset m_con
    xor  cx, cx
    call do_find            ; CON -> attr 40?

    ; --- перенос DTA в другой буфер, затем FindNext ---
    mov  dx, offset m_all
    xor  cx, cx
    mov  ah, 4Eh
    int  21h
    jc   @@fin
    mov  si, offset dta
    mov  di, offset dta2
    mov  cx, 43
    cld
    rep  movsb
    mov  dx, offset dta2
    mov  ah, 1Ah
    int  21h
    mov  dx, offset lbl_move
    call emit_str
    call crlf
    mov  ah, 4Fh
    int  21h
    jc   @@merr
    mov  bx, offset dta2
    call row_out
    jmp  @@fin
@@merr:
    push ax
    mov  dx, offset lbl_err
    call emit_str
    pop  ax
    call emit_hex16
    call crlf

@@fin:
    mov  dx, offset out_name
    xor  cx, cx
    mov  ah, 3Ch
    int  21h
    jc   @@ex
    mov  bx, ax
    mov  dx, offset out_buf
    mov  cx, out_ptr
    mov  ah, 40h
    int  21h
    mov  ah, 3Eh
    int  21h
@@ex:
    mov  ax, 4C00h
    int  21h

; DX = маска (0 и '$'), CX = атрибут
do_find proc
    push cx
    push dx
    mov  find_attr, cx
    mov  find_mask, dx
    mov  dx, offset lbl_m
    call emit_str
    mov  dx, find_mask
    call emit_str
    mov  dx, offset lbl_a
    call emit_str
    mov  ax, find_attr
    call emit_hex8
    call crlf
    pop  dx
    pop  cx
    mov  ah, 4Eh
    int  21h
    jc   @@err
@@row:
    mov  bx, offset dta
    call row_out
    mov  ah, 4Fh
    int  21h
    jnc  @@row
    ret
@@err:
    push ax
    mov  dx, offset lbl_err
    call emit_str
    pop  ax
    call emit_hex16
    call crlf
    ret
do_find endp

; BX = адрес DTA. Печатает: AA SSSSSSSS NAME
row_out proc
    push bx
    mov  al, [bx+15h]
    call emit_hex8
    mov  al, ' '
    call emit
    mov  ax, [bx+1Ch]
    call emit_hex16
    mov  ax, [bx+1Ah]
    call emit_hex16
    mov  al, ' '
    call emit
    lea  si, [bx+1Eh]
@@n:
    mov  al, [si]
    or   al, al
    jz   @@e
    call emit
    inc  si
    jmp  @@n
@@e:
    call crlf
    pop  bx
    ret
row_out endp

emit proc
    push bx
    mov  bx, out_ptr
    mov  out_buf[bx], al
    inc  bx
    mov  out_ptr, bx
    pop  bx
    ret
emit endp

emit_hex8 proc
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

emit_hex16 proc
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

emit_str proc
    push si
    mov  si, dx
@@l:
    lodsb
    cmp  al, '$'
    je   @@z
    call emit
    jmp  @@l
@@z:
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

find_mask dw 0
find_attr dw 0
out_ptr   dw 0
out_name  db 'PROBE2.OUT',0
lbl_m     db 'M=$'
lbl_a     db ' A=$'
lbl_err   db 'ERR AX=$'
lbl_move  db 'DTA-MOVE:$'

f_hid     db 'HIDDEN.TXT',0
m_hid     db 'HIDDEN.TXT',0,'$'
m_all     db '*.*',0,'$'
m_long    db 'LONG*',0,'$'
m_tilde   db '*~1*',0,'$'
m_dir     db 'DIR1\*.*',0,'$'
m_slash   db 'DIR1\',0,'$'
m_con     db 'CON',0,'$'

dta       db 43 dup(0)
dta2      db 43 dup(0)
out_buf   db 8192 dup(0)

end start