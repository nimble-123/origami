REPORT zfix_013.

CLASS lcl_obj DEFINITION.
  PUBLIC SECTION.
    DATA mv_attribute TYPE i.

    METHODS count
      IMPORTING iv_from         TYPE i
      RETURNING VALUE(rv_count) TYPE i.

    METHODS get_list
      EXPORTING et_messages    TYPE string_table
      RETURNING VALUE(rt_list) TYPE string_table.

    METHODS get_count
      RETURNING VALUE(rv_count) TYPE i.

    METHODS get_value
      IMPORTING iv_mode         TYPE c OPTIONAL
      EXPORTING ev_other        TYPE i
      RETURNING VALUE(rv_value) TYPE i.

    METHODS run
      IMPORTING iv_param TYPE i.
ENDCLASS.


CLASS lcl_obj IMPLEMENTATION.
  METHOD count.
    rv_count = iv_from.
  ENDMETHOD.

  METHOD get_list.
  ENDMETHOD.

  METHOD get_count.
    rv_count = 1.
  ENDMETHOD.

  METHOD get_value.
    rv_value = 1.
  ENDMETHOD.

  METHOD run.
    DATA lo_obj      TYPE REF TO lcl_obj.
    DATA lv_count    TYPE i.
    DATA lv_other    TYPE i.
    DATA lv_value    TYPE i.
    DATA lt_messages TYPE string_table.
    FIELD-SYMBOLS <lv_value> TYPE i.

    " rewritten: a local variable or an inline declaration, outside TRY
    lv_count = lo_obj->count( EXPORTING iv_from = 1 ).
    DATA(lt_list) = lo_obj->get_list( IMPORTING et_messages = lt_messages ).
    lv_count = lo_obj->get_count( ) ##NEEDED.
    lv_value = lo_obj->get_value( IMPORTING ev_other = lv_other ).
    FINAL(lv_final) = lcl_obj=>get_instance( )->get_count( ).
    lv_count = lo_obj->get_count( ).

    " kept: EXCEPTIONS, another inline declaration, a field symbol, an
    " attribute, a parameter, a receiver that is an output as well, comments
    lo_obj->get_count( RECEIVING  rv_count = lv_count
                       EXCEPTIONS failed   = 1 ).
    lo_obj->get_value( IMPORTING ev_other = DATA(lv_new)
                       RECEIVING rv_value = lv_value ).
    lo_obj->get_count( RECEIVING rv_count = <lv_value> ).
    lo_obj->get_count( RECEIVING rv_count = mv_attribute ).
    lo_obj->get_count( RECEIVING rv_count = iv_param ).
    lo_obj->get_value( IMPORTING ev_other = lv_other
                       RECEIVING rv_value = lv_other ).
    lo_obj->get_value(
*     iv_mode = 'A'
                       RECEIVING rv_value = lv_value ).

    " kept: in a TRY block
    TRY.
        lo_obj->get_count( RECEIVING rv_count = lv_count ).
      CATCH cx_root.
        RETURN.
    ENDTRY.
  ENDMETHOD.
ENDCLASS.
