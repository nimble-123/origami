REPORT zfix_030.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    TYPES: BEGIN OF ty_item,
             active TYPE abap_bool,
             id     TYPE i,
           END OF ty_item.

    TYPES tt_item TYPE STANDARD TABLE OF ty_item WITH EMPTY KEY.

    METHODS run
      IMPORTING it_items TYPE tt_item.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA ls_item  TYPE ty_item.
    DATA lv_count TYPE i.
    DATA a        TYPE i.
    DATA b        TYPE i.
    DATA c        TYPE i.
    DATA d        TYPE i.
    DATA e        TYPE i.
    DATA f        TYPE i.
    DATA g        TYPE i.
    DATA h        TYPE i.

    " the example: eight statements in the block
    LOOP AT it_items INTO ls_item.
      lv_count = lv_count + 1.
      IF ls_item-active <> abap_true.
        CONTINUE.
      ENDIF.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ENDLOOP.

    " the end chain: both blocks, with comments around the first
    DO 2 TIMES.
      " guard
      IF lv_count >= 3. " why
        CONTINUE.
      ENDIF.
      a = 1.
      b = 2.
      IF ls_item-id IS INITIAL.
        CONTINUE.
      ENDIF.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
      i = 9.
      j = 10.
    " the end
    ENDDO.

    WHILE lv_count < 9.
      lv_count = lv_count + 1.
      IF NOT ( lv_count > 2 AND lv_count < 8 ).
        CONTINUE.
      ENDIF.
      a = 1.
      b = 2.
      c = 3.
      d = 4.
      e = 5.
      f = 6.
      g = 7.
      h = 8.
    ENDWHILE.

    " kept: too few statements, exceptional logic, ELSE, a data object,
    " comments inside, a statement behind the block, a SELECT loop
    LOOP AT it_items INTO ls_item.
      IF ls_item-active = abap_true.
        a = 1.
      ENDIF.
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      IF ls_item-active = abap_true.
        a = 1.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        RAISE EXCEPTION NEW cx_failed( ).
      ENDIF.
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      IF ls_item-active = abap_true.
        a = 1.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        h = 8.
      ELSE.
        a = 2.
      ENDIF.
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      IF ls_item-active.
        a = 1.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        h = 8.
      ENDIF.
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      IF     ls_item-id     = 1 " one
         AND ls_item-active = abap_true.
        a = 1.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        h = 8.
      ENDIF. " done
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      IF ls_item-id = 2.
        a = 1.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        h = 8.
      ENDIF.
      lv_count = lv_count + 1.
    ENDLOOP.

    SELECT id FROM zdemo INTO a.
      IF a = 3.
        b = 2.
        c = 3.
        d = 4.
        e = 5.
        f = 6.
        g = 7.
        h = 8.
        lv_count = 9.
      ENDIF.
    ENDSELECT.
  ENDMETHOD.
ENDCLASS.
