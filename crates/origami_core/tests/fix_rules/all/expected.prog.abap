REPORT zfix_all.

PARAMETERS p_max TYPE i DEFAULT 10.
DATA gv_flag TYPE abap_bool.
DATA: gv_a TYPE i,
      gv_b TYPE i.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING io_object    TYPE REF TO object
      RETURNING VALUE(rv_ok) TYPE abap_bool.

    METHODS handle
      IMPORTING iv_event TYPE i
                iv_other TYPE i
                !text    TYPE string.

    METHODS on_changed FOR EVENT changed OF lcl_demo
      IMPORTING e_row e_column !sender.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    DATA lt_items TYPE STANDARD TABLE OF i WITH EMPTY KEY.
    DATA lv_count TYPE i.
    DATA lv_other TYPE i.
    DATA eq       TYPE i.
    FIELD-SYMBOLS <ls_item> TYPE i.

    " all three rules in one statement or file
    IF lv_count = 1 AND io_object IS NOT BOUND.
      lv_count = 2.
    ELSEIF lv_count <> 2 OR lv_other IS NOT INITIAL.
      lv_count = 3.
    ENDIF.

    CHECK lv_count = 1.
    ASSERT <ls_item> IS NOT ASSIGNED.
    CHECK lv_other IS NOT INITIAL.
    CHECK: lv_count = 1, NOT lv_other IS INITIAL.
    rv_ok = xsdbool( lv_count IS NOT INITIAL AND lv_other >= p_max ).
    lv_other = lv_count.

    LOOP AT lt_items ASSIGNING <ls_item> WHERE table_line > p_max AND table_line IS NOT INITIAL.
      lv_count = lv_count + 1.
    ENDLOOP.

    " comments near the anchors
    IF lv_count < " the lower limit
      3.
      lv_count = 4.
    ENDIF.
    IF " still needed?
      lv_other IS NOT INITIAL.
      lv_count = 5.
    ENDIF.
    DATA " comment on declaration
    lv_late TYPE i.
    DATA lv_pragma TYPE i ##NEEDED.

    " the rules ABAP-FIX-004 to 009
    lv_other = lv_count.
    lv_count = lv_other.
    lv_other = lv_count ##NEEDED.
    MOVE EXACT lv_count TO lv_other.
    MOVE: lv_count TO lv_other, lv_other TO lv_count.
    rv_ok = io_object->check( iv_a = 1 ).
    lv_count += 1.
    lv_count += 2.
    lv_count -= lv_other. " one less
    lv_count *= p_max.
    lv_count /= 2.
    ADD lv_count THEN lv_other UNTIL p_max GIVING lv_late.
    IF lv_count = 1 AND lv_other IS NOT INITIAL.
      lv_count = 8.
    ENDIF.
    CHECK lv_count = 3.
    rv_ok = xsdbool( lv_count = 3 ).
    rv_ok = io_object->check( iv_a = lv_count ).
    io_object->check( EXPORTING iv_a = lv_count
                      IMPORTING ev_b = lv_other ).

    " forms that stay as written
    IF eq EQ 1 OR NOT ( lv_count IS INITIAL ).
      lv_count = 6.
    ENDIF.
    IF NOT lv_count IS NOT INITIAL.
      lv_count = 7.
    ENDIF.
    DATA ##NEEDED: lv_p TYPE i.
    DATA: lv_c TYPE i,
          lv_d TYPE i.
    SUBMIT zreport WITH p_flag EQ abap_true AND RETURN.
  ENDMETHOD.
ENDCLASS.

" a structure over several statements: the colons inside stay
TYPES BEGIN OF ty_row.
  TYPES: count TYPE i.
TYPES: END OF ty_row.
DATA gs_row TYPE ty_row.
