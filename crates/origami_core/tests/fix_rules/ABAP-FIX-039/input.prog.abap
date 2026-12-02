REPORT zfix_039.

" the adress is seperate
* Fetch xml contents atleast for 1 time
DATA lv_name TYPE string. " recieved the lenght

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    TRY.
        lv_name = lv_name.
      CATCH cx_static_check. " cx_x doesnt exist on 740sp05
    ENDTRY.

    " Adress and ADRESS, lv_adress, /dmo/adress, ls_x-adress: only the first is a typo
    lv_name = 'the adress is seperate'.
    " the colour of the behaviour is no typo
    " a word before a quote: the adress' name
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

    " Two typos in one comment: seperate and recieve
    " and one at the end of the file
  ENDMETHOD.
ENDCLASS.
* the last lenght
