REPORT zfix_002.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING io_object    TYPE REF TO object
                it_items     TYPE STANDARD TABLE
      RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    TYPES: BEGIN OF ty_row,
             obj_type TYPE c LENGTH 4,
             id       TYPE i,
           END OF ty_row.
    DATA lt_results TYPE STANDARD TABLE OF ty_row WITH EMPTY KEY.
    DATA lv_a       TYPE i.
    DATA lv_b       TYPE i.
    DATA lo_object  TYPE REF TO object.
    FIELD-SYMBOLS <ls_data>   TYPE ty_row.
    FIELD-SYMBOLS <ls_result> TYPE ty_row.

    " the included forms
    IF lo_object IS NOT BOUND.
      lv_a = 1.
    ELSEIF lv_b IS NOT INITIAL.
      lv_a = 2.
    ENDIF.

    IF        lv_a           = 1
          AND it_items[ 1 ] IS NOT INITIAL
       OR lv_b = 2.
      lv_a = 3.
    ENDIF.
    IF lv_a = 1 AND ( lv_b IS NOT INITIAL OR lv_a IS INITIAL ).
      lv_a = 4.
    ENDIF.
    IF lo_object IS NOT INSTANCE OF cl_abap_typedescr AND lv_a IS NOT SUPPLIED.
      lv_a = 5.
    ENDIF.

    WHILE lv_a IS NOT INITIAL.
      lv_a = lv_a - 1.
    ENDWHILE.

    CHECK lv_b IS NOT INITIAL.
    ASSERT <ls_data> IS NOT ASSIGNED.

    LOOP AT lt_results ASSIGNING <ls_result> WHERE obj_type IS NOT INITIAL.
      lv_a = lv_a + 1.
    ENDLOOP.

    SELECT * FROM zitems WHERE flag IS NOT NULL INTO TABLE @DATA(lt_rows).

    rv_ok = boolc( lo_object IS NOT INSTANCE OF cl_any ).
    rv_ok = xsdbool( lv_a IS NOT INITIAL OR lv_b IS NOT INITIAL ).
    lv_a = COND #( WHEN lv_b IS NOT INITIAL
                   THEN 1
                   ELSE 2 ).

    " comments and pragmas near the anchor
    IF " still needed?
      lv_a IS NOT INITIAL.
      lv_b = 1.
    ENDIF.
    IF     lv_a  = 1
       AND " the second condition
        lv_b IS NOT INITIAL.
      lv_b = 2.
    ENDIF.
    IF     lv_a = 1
       AND " one
        NOT " two
       lv_b IS INITIAL.
      lv_b = 3.
    ENDIF.
    IF NOT lv_a ##NEEDED IS INITIAL.
      lv_b = 4.
    ENDIF.

    " not rewritten
    IF NOT ( lv_a IS INITIAL ).
      lv_b = 5.
    ENDIF.
    IF NOT lv_a IS NOT INITIAL.
      lv_b = 6.
    ENDIF.
    IF NOT lv_a IN it_items.
      lv_b = 7.
    ENDIF.
    IF NOT lv_a = lv_b.
      lv_b = 8.
    ENDIF.
    IF lv_a NOT IN it_items.
      lv_b = 9.
    ENDIF.
    IF NOT lv_a IS NOT INITIAL.
      lv_b = 10.
    ENDIF.
  ENDMETHOD.
ENDCLASS.
