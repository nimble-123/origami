REPORT zfix_034.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    " rewritten
    DATA: a TYPE string ##NEEDED,
          b TYPE string.
    DATA lv_x TYPE string.

    lv_x = 'abc' ##NO_TEXT. " some text
    DATA d TYPE string ##NEEDED.
    DATA f TYPE i ##NEEDED.
    lv_x = 'abc' ##CURSOR_LOST.
    lv_x = 'abc' ##NO_TEXT ##NEEDED.

    " kept: a colon, a column list, two blanks, the same code, Code Inspector,
    " two pragmas, a lower-case ID, text lines, other tokens
    DATA: "#EC NEEDED
    c TYPE string.
    SELECT carrid, "#EC NEEDED
           connid
      FROM spfli
      INTO TABLE @DATA(lt).
    lv_x = 'abc'. "#EC NOTEXT  some text
    DATA e TYPE string ##needed. "#EC NEEDED
    lv_x = a. "#EC CI_SUBRC
    zcl_x=>m( 'a' ). "#EC LIT_INCOMP
    lv_x = a. "#EC needed
    lv_x = a
      + b "#EC NEEDED
      + c.
    lv_x = |{ a }|. "#AU Risk_Level Harmless
    lv_x = a. "#EC *
    lv_x = zcl_x=>m( a = 1
                     b = 2 "#EC NEEDED
      ).
  ENDMETHOD.
ENDCLASS.

DEFINE macro.
  lv_x = 1. "#EC NEEDED
END-OF-DEFINITION.
