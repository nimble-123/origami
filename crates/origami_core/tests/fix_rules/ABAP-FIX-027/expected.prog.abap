REPORT zfix_027.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    TYPES: BEGIN OF ty_item,
             id     TYPE i,
             active TYPE abap_bool,
             object TYPE string,
           END OF ty_item.

    TYPES tt_item TYPE STANDARD TABLE OF ty_item WITH EMPTY KEY.

    METHODS run
      IMPORTING it_items TYPE tt_item
                lo_x     TYPE REF TO lcl_demo.

    METHODS is_valid
      IMPORTING is_item      TYPE ty_item
      RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD is_valid.
    rv_ok = abap_true.
  ENDMETHOD.

  METHOD run.
    DATA lt_range TYPE RANGE OF i.
    DATA lv_x     TYPE i.
    DATA ls_item  TYPE ty_item.

    " rewritten
    LOOP AT it_items INTO ls_item.
      IF ls_item-active <> abap_true.
        CONTINUE.
      ENDIF.
      " leading comment lines and a comment behind the period stay
      IF NOT lo_x->is_valid( ls_item ). " the method decides
        CONTINUE.
      ENDIF.
      IF NOT ( ls_item-object <> 'SICF' AND ls_item-object <> 'CPUB' ).
        CONTINUE.
      ENDIF.
      IF ls_item-id IN lt_range.
        CONTINUE.
      ENDIF.
      IF ls_item-id <> 1.
        CONTINUE.
      ENDIF.
      IF ls_item-id IS INITIAL.
        CONTINUE.
      ENDIF.
      IF ls_item-id NOT BETWEEN 1 AND 5.
        CONTINUE.
      ENDIF.
      IF ls_item-object NP 'Z*'.
        CONTINUE.
      ENDIF.
      IF NOT ( ls_item-id < 4 OR ls_item-id > 8 ).
        CONTINUE.
      ENDIF.
      IF ls_item-id IS INITIAL.
        CONTINUE.
      ENDIF.
    ENDLOOP.

    DO 3 TIMES.
      IF lv_x = 2.
        IF lv_x <> 1.
          CONTINUE.
        ENDIF.
      ENDIF.
    ENDDO.

    WHILE lv_x < 3.
      lv_x = lv_x + 1.
      IF lv_x <> 2.
        CONTINUE.
      ENDIF.
    ENDWHILE.

    SELECT id FROM zdemo INTO lv_x.
      IF lv_x <= 1.
        CONTINUE.
      ENDIF.
    ENDSELECT.

    LOOP AT it_items INTO ls_item.
      TRY.
          TRY.
              lv_x = 1.
            CLEANUP.
              CLEAR lv_x.
          ENDTRY.
          IF lv_x <> 1.
            CONTINUE.
          ENDIF.
        CATCH cx_root.
      ENDTRY.
    ENDLOOP.

    " kept: no condition, a chain, a selection table, a comment inside,
    " a pragma, outside loops, in a CLEANUP block
    LOOP AT it_items INTO ls_item.
      CHECK.
      CHECK: ls_item-id IS BOUND, ls_item-object IS BOUND.
      CHECK lt_range.
      CHECK     lv_x       = 1 " the first
            AND ls_item-id = 2.
      CHECK lv_x = 3 ##NEEDED.
      CHECK select-options.
    ENDLOOP.

    LOOP AT it_items INTO ls_item.
      TRY.
          lv_x = 1.
        CLEANUP.
          CHECK lv_x = 1.
      ENDTRY.
    ENDLOOP.

    CHECK lv_x = 1.
  ENDMETHOD.
ENDCLASS.

DEFINE check_it.
  CHECK &1 = 1.
END-OF-DEFINITION.

START-OF-SELECTION.
  DO 2 TIMES.
    IF sy-index <> 1.
      CONTINUE.
    ENDIF.
  ENDDO.
