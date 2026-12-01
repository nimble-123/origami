REPORT zfix_011.

CLASS lcx_error DEFINITION INHERITING FROM cx_static_check.
  PUBLIC SECTION.
    CONSTANTS: BEGIN OF not_found,
                 msgid TYPE symsgid VALUE 'ZZ',
                 msgno TYPE symsgno VALUE '001',
               END OF not_found.

    METHODS constructor
      IMPORTING textid   LIKE if_t100_message=>t100key OPTIONAL
                previous LIKE previous                 OPTIONAL.
ENDCLASS.


CLASS lcx_error IMPLEMENTATION.
  METHOD constructor ##ADT_SUPPRESS_GENERATION.
    super->constructor( previous = previous ).
  ENDMETHOD.
ENDCLASS.


CLASS lcl_checker DEFINITION.
  PUBLIC SECTION.
    METHODS check
      IMPORTING iv_value TYPE i
      RAISING   lcx_error.

    METHODS wait
      IMPORTING iv_seconds TYPE i
      RAISING   lcx_error.
ENDCLASS.


CLASS lcl_checker IMPLEMENTATION.
  METHOD check.
    DATA lx_root TYPE REF TO cx_root.

    IF iv_value < 0.
      RAISE EXCEPTION NEW lcx_error( ).
    ENDIF.
    IF iv_value = 0.
      RAISE EXCEPTION NEW lcx_error( textid   = lcx_error=>not_found
                                     previous = lx_root ).
    ENDIF.
    IF iv_value > 100.
      RAISE EXCEPTION NEW lcx_error( textid   = lcx_error=>not_found
                                     previous = lx_root ).
    ENDIF.
    IF iv_value = 50.
      RAISE EXCEPTION NEW lcx_error( ) ##NO_TEXT.
    ENDIF.
    RAISE RESUMABLE EXCEPTION NEW lcx_error( ).
    RAISE EXCEPTION " no handler expected
      NEW lcx_error( ).
    RAISE SHORTDUMP NEW cx_sy_itab_error( textid = cx_sy_itab_error=>cx_root ).

    " kept: MESSAGE, an object, a comment behind the class, a chain
    RAISE EXCEPTION TYPE lcx_error MESSAGE e001(zz) WITH iv_value.
    RAISE EXCEPTION TYPE lcx_error USING MESSAGE.
    RAISE EXCEPTION lx_root.
    RAISE EXCEPTION NEW lcx_error( ).
    RAISE EXCEPTION TYPE lcx_error " the class
      EXPORTING previous = lx_root.
    RAISE EXCEPTION TYPE: lcx_error.
  ENDMETHOD.

  METHOD wait.
    RAISE EXCEPTION NEW lcx_error( ).
  ENDMETHOD.
ENDCLASS.
