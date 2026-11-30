REPORT zfix_008.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS create IMPORTING iv_name TYPE string
                         RETURNING VALUE(ro_demo) TYPE REF TO lcl_demo.
    METHODS constructor IMPORTING iv_name TYPE string OPTIONAL.
    METHODS get IMPORTING iv_a TYPE i OPTIONAL
                          iv_b TYPE i OPTIONAL
                RETURNING VALUE(rv_result) TYPE i.
    METHODS put IMPORTING iv_a TYPE i
                          iv_b TYPE i OPTIONAL
                EXPORTING ev_c TYPE i.
    METHODS exporting_param IMPORTING exporting TYPE i OPTIONAL.
    METHODS chain RETURNING VALUE(ro_demo) TYPE REF TO lcl_demo.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD create.
  ENDMETHOD.
  METHOD constructor.
  ENDMETHOD.
  METHOD get.
  ENDMETHOD.
  METHOD put.
  ENDMETHOD.
  METHOD exporting_param.
  ENDMETHOD.
  METHOD chain.
  ENDMETHOD.

  METHOD run.
    DATA lo_obj TYPE REF TO lcl_demo.
    DATA lv_result TYPE i.
    DATA lv_c TYPE i.
    DATA lv_text TYPE string.

    " the included forms
    lo_obj->put( EXPORTING iv_a = 1 ).
    lo_obj->put( exporting iv_a = 1 iv_b = 2 ).
    lv_result = lo_obj->get( EXPORTING iv_a = 1 ).
    lv_result = lo_obj->get( EXPORTING iv_a = lo_obj->get( EXPORTING iv_b = 1 ) ).
    lcl_demo=>create( EXPORTING iv_name = 'demo' ).
    lo_obj = lcl_demo=>create( EXPORTING iv_name = 'demo' ).
    CALL METHOD lo_obj->put( EXPORTING iv_a = 1 ).
    lo_obj->put( EXPORTING iv_a = lo_obj->get( IMPORTING ev_c = lv_c ) ).
    lo_obj->chain( )->put( EXPORTING iv_a = 1 ).
    lo_obj->put(
      EXPORTING
        iv_a = 1
        iv_b = 2 ).
    IF lo_obj->get( EXPORTING iv_a = 1 ) = 2.
      lv_result = 3.
    ENDIF.
    CASE lo_obj->get( EXPORTING iv_a = 1 ).
      WHEN 1.
        lv_result = 4.
    ENDCASE.
    WRITE lo_obj->get( EXPORTING iv_a = 1 ).
    MESSAGE lo_obj->get( EXPORTING iv_a = 1 ) TYPE 'I'.
    lv_text = |value { lo_obj->get( EXPORTING iv_a = 1 ) }|.

    " pragmas and comments near the anchors
    lo_obj->put( EXPORTING " the call needs only inputs
                           iv_a = 1 ).
    lo_obj->put( " the comment of the bracket
      EXPORTING iv_a = 1 ).
    lo_obj->put(
      " a comment line in front of EXPORTING
      EXPORTING iv_a = 1 ).
    lo_obj->put( EXPORTING iv_a = 1 ) ##NEEDED.
    lo_obj->put( EXPORTING iv_a = 1 " the comment before the bracket
                 ).

    " forms that stay as written
    lo_obj->put( EXPORTING iv_a = 1 IMPORTING ev_c = lv_c ).
    lo_obj->get( EXPORTING iv_a = 1 RECEIVING rv_result = lv_result ).
    lo_obj->put( EXPORTING importing = 1 ).
    lo_obj->exporting_param( EXPORTING exporting = 1 ).
    lo_obj = NEW ##NEEDED lcl_demo( EXPORTING iv_name = 'demo' ).
    NEW lcl_demo( )->put( EXPORTING iv_a = 1 ).
    CALL METHOD lo_obj->put EXPORTING iv_a = 1.
    CALL FUNCTION 'Z_FUNC' EXPORTING iv_a = 1.
    CREATE OBJECT lo_obj EXPORTING iv_name = 'demo'.
    lo_obj = NEW lcl_demo( EXPORTING iv_name = 'demo' ).
    lo_obj = NEW #( EXPORTING iv_name = 'demo' ).
    RAISE EXCEPTION NEW cx_sy_itab_error( EXPORTING previous = sy ).
    lo_obj->put(EXPORTING iv_a = 1 ).
    lo_obj->put( ##NEEDED EXPORTING iv_a = 1 ).
    lo_obj->put( EXPORTING ##NEEDED iv_a = 1 ).
    lo_obj->put( " a comment on the bracket
      EXPORTING " and one on EXPORTING
      iv_a = 1 ).
    lo_obj->put( iv_a = 1 ).
    my_macro lo_obj->put( EXPORTING iv_a = 1 ).
  ENDMETHOD.
ENDCLASS.

DEFINE call_it.
  lo_obj->put( EXPORTING &1 = &2 ).
END-OF-DEFINITION.
