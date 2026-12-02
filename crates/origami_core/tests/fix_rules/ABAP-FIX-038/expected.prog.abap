REPORT zfix_038.

DATA lv_name  TYPE I_CountryText-CountryName.
DATA lt_c     TYPE STANDARD TABLE OF I_CountryText WITH EMPTY KEY.
DATA ls_struc TYPE I_CountryText.
DATA lo_obj   TYPE REF TO object.

CLASS lcl_demo DEFINITION.
  PUBLIC SECTION.
    METHODS run
      IMPORTING i_country TYPE i.
ENDCLASS.


CLASS lcl_demo IMPLEMENTATION.
  METHOD run.
    SELECT FROM I_CountryText FIELDS country, countryname INTO TABLE @lt_c.

    IF ls_struc-CurrencyCode IS INITIAL.
      lv_name = |{ ls_struc-CountryName }|.
    ENDIF.

    READ ENTITIES OF /DMO/I_AgencyTP IN LOCAL MODE ENTITY agency ALL FIELDS WITH VALUE #( ) RESULT DATA(lt_a).

    lv_name = ls_struc-CountryName.
    lv_name = LS_STRUC-CountryName.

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
