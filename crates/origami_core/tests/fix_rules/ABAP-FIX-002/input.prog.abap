REPORT zfix_002.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run IMPORTING io_object TYPE REF TO object
                          it_items TYPE STANDARD TABLE
                RETURNING VALUE(rv_ok) TYPE abap_bool.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    TYPES: BEGIN OF ty_row,
             obj_type TYPE c LENGTH 4,
             id       TYPE i,
           END OF ty_row.
    DATA lt_results TYPE STANDARD TABLE OF ty_row WITH EMPTY KEY.
    DATA lv_a TYPE i.
    DATA lv_b TYPE i.
    DATA lo_object TYPE REF TO object.
    FIELD-SYMBOLS <ls_data> TYPE ty_row.
    FIELD-SYMBOLS <ls_result> TYPE ty_row.

    " the included forms
    IF NOT lo_object IS BOUND.
      lv_a = 1.
    ELSEIF not lv_b is initial.
      lv_a = 2.
    ENDIF.

    IF lv_a = 1 AND NOT it_items[ 1 ] IS INITIAL OR lv_b = 2.
      lv_a = 3.
    ENDIF.
    IF lv_a = 1 AND ( NOT lv_b IS INITIAL OR lv_a IS INITIAL ).
      lv_a = 4.
    ENDIF.
    IF NOT lo_object IS INSTANCE OF cl_abap_typedescr AND NOT lv_a IS SUPPLIED.
      lv_a = 5.
    ENDIF.

    WHILE NOT lv_a IS INITIAL.
      lv_a = lv_a - 1.
    ENDWHILE.

    CHECK NOT lv_b IS INITIAL.
    ASSERT NOT <ls_data> IS ASSIGNED.

    LOOP AT lt_results ASSIGNING <ls_result> WHERE NOT obj_type IS INITIAL.
      lv_a = lv_a + 1.
    ENDLOOP.

    SELECT * FROM zitems WHERE NOT flag IS NULL INTO TABLE @DATA(lt_rows).

    rv_ok = boolc( NOT lo_object IS INSTANCE OF cl_any ).
    rv_ok = xsdbool( NOT lv_a IS INITIAL OR NOT lv_b IS INITIAL ).
    lv_a = COND #( WHEN NOT lv_b IS INITIAL THEN 1 ELSE 2 ).

    " comments and pragmas near the anchor
    IF NOT " still needed?
       lv_a IS INITIAL.
      lv_b = 1.
    ENDIF.
    IF lv_a = 1 AND " the second condition
       NOT lv_b IS INITIAL.
      lv_b = 2.
    ENDIF.
    IF lv_a = 1 AND " one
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
    IF NOT NOT lv_a IS INITIAL.
      lv_b = 10.
    ENDIF.
  ENDMETHOD.
ENDCLASS.
