REPORT zfix_033.

CLASS lcl_Adf_Service DEFINITION.
  PUBLIC SECTION.
    METHODS set_requests.
    METHODS long_method.
ENDCLASS.

CLASS lcl_Adf_Service IMPLEMENTATION.
  METHOD set_requests.
    DATA lv_a TYPE i.
    IF lv_a IS NOT INITIAL.
      lv_a = 1.
    ENDIF. " IF lv_a IS NOT INITIAL.
    IF <lft_tab> IS ASSIGNED.
      lv_a = 2.
    ENDIF. " <lft_tab> IS ASSIGNED
    LOOP AT lt_items INTO ls_item.
      lv_a = 3.
    ENDLOOP. " LOOP AT lt_items INTO ls_item....
    DO 2 TIMES.
      lv_a = 4.
    ENDDO.  "DO 2 TIMES
  ENDMETHOD.                    "set_requests

  METHOD long_method.
    DATA lv_a TYPE i.
    IF lv_a = 1.
      lv_a = 1.
      lv_a = 2.
      lv_a = 3.
      lv_a = 4.
      lv_a = 5.
      lv_a = 6.
      lv_a = 7.
      lv_a = 8.
      lv_a = 9.
      lv_a = 10.
      lv_a = 11.
      lv_a = 12.
      lv_a = 13.
      lv_a = 14.
      lv_a = 15.
      lv_a = 16.
      lv_a = 17.
      lv_a = 18.
      lv_a = 19.
      lv_a = 20.
      lv_a = 21.
    ENDIF. " IF lv_a = 1
    " kept: at items, a pseudo comment, ABAP Doc, another block, a dot too many
    LOOP AT lt_items INTO ls_item.
      lv_a = 3.
    ENDLOOP. " at items
    IF lv_a = 2.
      lv_a = 4.
    ENDIF. "#EC NEEDED
    IF lv_a = 3.
      lv_a = 5.
    ENDIF. "! IF lv_a = 3
    IF lv_a = 5.
      lv_a = 6.
    ENDIF. " IF lv_a = 5..... a lot
    IF lv_a = 6.
      lv_a = 7.
    ELSE. " ELSE
      lv_a = 8.
    ENDIF. " lcl_x DEFINITION
    IF lv_a = 7.
      lv_a = 9.
    ENDIF. " IF lv_a = 'a b'
  ENDMETHOD.                    "long_method
ENDCLASS.                       "lcl_Adf_Service

DEFINE macro.
  IF &1.
  ENDIF. " IF &1
END-OF-DEFINITION.
