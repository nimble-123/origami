REPORT zfix_039.

" the address is separate
* Fetch xml contents at least for 1 time
DATA lv_name TYPE string. " received the length

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    TRY.
        lv_name = lv_name.
      CATCH cx_static_check. " cx_x doesn't exist on 740sp05
    ENDTRY.

    " Address and ADRESS, lv_adress, /dmo/adress, ls_x-adress: only the first is a typo
    lv_name = 'the adress is seperate'.
    " the colour of the behaviour is no typo
    " a word before a quote: the address' name
    " two quotes make it look like a literal: the 'adress' name

    " kept: code-like, ABAP Doc, pseudo comment, generated, MESSAGE
    " lv_x = adress.
*   adress TYPE string,
    "! the adress is seperate
    lv_name = lv_name. "#EC NEEDED adress
    " the adress for the message
    MESSAGE e001(zz).
    ##NEEDED
    " the adress for the message
    MESSAGE e001(zz).
  " Two typos in one comment: separate and receive
  " and one at the end of the file
  ENDMETHOD.
ENDCLASS.
* the last length
