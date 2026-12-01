REPORT zfix_012.

CLASS lcl_util DEFINITION.
  PUBLIC SECTION.
    CLASS-METHODS log
      IMPORTING iv_text TYPE string.

    CLASS-METHODS read_all
      IMPORTING  iv_key  TYPE string
      EXPORTING  es_data TYPE string
      EXCEPTIONS not_found.
ENDCLASS.


CLASS lcl_obj DEFINITION.
  PUBLIC SECTION.
    METHODS refresh.

    METHODS get_next
      RETURNING VALUE(ro_next) TYPE REF TO lcl_obj.

    METHODS read
      IMPORTING  iv_key  TYPE string
      EXPORTING  es_data TYPE string
      EXCEPTIONS not_found.

    METHODS count
      IMPORTING iv_from         TYPE i
      RETURNING VALUE(rv_count) TYPE i.

    METHODS init.
ENDCLASS.


CLASS lcl_base DEFINITION.
  PUBLIC SECTION.
    METHODS constructor
      IMPORTING previous TYPE REF TO cx_root OPTIONAL.
ENDCLASS.


CLASS lcl_derived DEFINITION INHERITING FROM lcl_base.
  PUBLIC SECTION.
    METHODS constructor.
ENDCLASS.


CLASS lcl_derived IMPLEMENTATION.
  METHOD constructor.
    DATA lx_root TYPE REF TO cx_root.

    super->constructor( EXPORTING previous = lx_root ).
  ENDMETHOD.
ENDCLASS.

START-OF-SELECTION.
  DATA lo_obj    TYPE REF TO lcl_obj.
  DATA lv_text   TYPE string.
  DATA ls_data   TYPE string.
  DATA lv_count  TYPE i.
  DATA lv_class  TYPE string VALUE `LCL_OBJ`.
  DATA lv_method TYPE string VALUE `REFRESH`.
  DATA lt_par    TYPE abap_parmbind_tab.

  " forms without brackets
  lo_obj->refresh( ).
  lcl_util=>log( EXPORTING iv_text = lv_text ).
  lo_obj->read( EXPORTING  iv_key    = `a`
                IMPORTING  es_data   = ls_data
                EXCEPTIONS not_found = 1
                           OTHERS    = 2 ).
  lo_obj->count( EXPORTING iv_from  = 1
                 RECEIVING rv_count = lv_count ).
  lo_obj->get_next( ).
  lo_obj->read( IMPORTING es_data = ls_data
                CHANGING  iv_key  = lv_text ).
  lo_obj->refresh( ) ##NO_TEXT.
  lo_obj->count( EXPORTING iv_from = 1 ) ##NO_TEXT.

  " a call with brackets: only the prefix goes
  lo_obj->get_next( ).
  lcl_util=>log( iv_text = lv_text ).
  lo_obj->count( iv_from = 1 ).

  " a comment line in front
  " and one between the parameters
  lcl_util=>read_all( EXPORTING  iv_key    = `a`
*     iv_mode = 'A'
                      IMPORTING  es_data   = ls_data
                      EXCEPTIONS not_found = 1 ).

  " kept: dynamic, PARAMETER-TABLE, OLE, chains, no underscore, comments
  CALL METHOD lo_obj->(lv_method).
  CALL METHOD (lv_class)=>log.
  CALL METHOD lo_obj->(lv_method)
    PARAMETER-TABLE lt_par.
  CALL METHOD lo_obj->refresh
    PARAMETER-TABLE lt_par.
  CALL METHOD: lo_obj->refresh, lo_obj->init.
  CALL METHOD lo_obj->refresh " the refresh
    EXPORTING iv_x = 1.
  lo_obj->init( ).
