; DX = имя. Печатает "ATTR <name> = XX" или ошибку
get_attr proc
    mov  ga_name, dx
    mov  dx, offset lbl_at
    call emit_str
    mov  dx, ga_name
    call emit_str
    mov  dx, offset lbl_eq
    call emit_str
    mov  dx, ga_name
    mov  ax, 4300h
    int  21h
    jc   @@ga_err
    mov  ax, cx
    call emit_hex8
    call crlf
    ret
@@ga_err:
    push ax
    mov  dx, offset lbl_err
    call emit_str
    pop  ax
    call emit_hex16
    call crlf
    ret
get_attr endp

; BX = адрес DTA. Печатает: AA SSSSSSSS NAME
row_out proc
    push bx
    mov  si, bx
    add  si, 15h
    mov  al, [si]
    call emit_hex8
    mov  al, ' '
    call emit
    mov  si, bx
    add  si, 1Ch
    mov  ax, [si]
    call emit_hex16
    mov  si, bx
    add  si, 1Ah
    mov  ax, [si]
    call emit_hex16
    mov  al, ' '
    call emit
    mov  si, bx
    add  si, 1Eh
@@ro_next:
    mov  al, [si]
    or   al, al
    jz   @@ro_end
    call emit
    inc  si
    jmp  @@ro_next
@@ro_end:
    call crlf
    pop  bx
    ret
row_out endp

emit_str proc
    push si
    mov  si, dx
@@es_loop:
    mov  al, [si]
    or   al, al
    jz   @@es_end
    cmp  al, '$'
    je   @@es_end
    call emit
    inc  si
    jmp  @@es_loop
@@es_end:
    pop  si
    ret
emit_str endp