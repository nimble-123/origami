REPORT zfix_038.

DATA lv_name TYPE i_countrytext-countryname.
DATA lt_c TYPE STANDARD TABLE OF i_countrytext WITH EMPTY KEY.
DATA ls_struc TYPE i_countrytext.
DATA lo_obj TYPE REF TO object.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run IMPORTING i_country TYPE i.
ENDCLASS.

CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    SELECT FROM i_countrytext FIELDS country, countryname INTO TABLE @lt_c.

    IF ls_struc-currencycode IS INITIAL.
      lv_name = |{ ls_struc-countryname }|.
    ENDIF.

    READ ENTITIES OF /dmo/i_agencytp IN LOCAL MODE
      ENTITY agency ALL FIELDS WITH VALUE #( ) RESULT DATA(lt_a).

    LV_NAME = LS_STRUC-COUNTRYNAME.
    lv_name = LS_STRUC-countryname.

    " Left: shorter than 11 characters, a part in mixed case, behind a
    " selector, a literal, a name without a sure spelling
    lv_name = ls_struc-price.
    lv_name = ls_struc-CountryNAME.
    lv_name = lo_obj->countryname.
    lv_name = 'countryname'.
    SELECT FROM /dmo/i_carrier FIELDS carrid INTO TABLE @DATA(lt_carrier).
* lv_name = ls_struc-countryname.
  ENDMETHOD.
ENDCLASS.
