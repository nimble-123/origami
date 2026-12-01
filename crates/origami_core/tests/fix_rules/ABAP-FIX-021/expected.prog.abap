REPORT zfix_021.

CLASS lcl_data DEFINITION.
  PUBLIC SECTION.
    TYPES ty_range TYPE RANGE OF string.

    METHODS run
      IMPORTING iv_carrier TYPE s_carr_id.
ENDCLASS.


CLASS lcl_data IMPLEMENTATION.
  METHOD run.
    DATA lt_range TYPE ty_range.
    DATA lt_seats TYPE STANDARD TABLE OF sflight WITH EMPTY KEY.
    DATA lt_x     TYPE STANDARD TABLE OF zs_line WITH EMPTY KEY.
    DATA lv_a     TYPE i.

    " rewritten: values that every row has
    lt_range = VALUE #( sign   = 'I'
                        option = 'EQ'
                        ( low = 'A' )
                        ( low = 'B' ) ).
    lt_seats = VALUE #( carrid = iv_carrier
                        ( seatsmax = 100 )
                        ( seatsmax = 200 ) ).
    lt_x = VALUE #( BASE lt_x
                    a = 'X'
                    ( b = 2 )
                    ( b = 3 ) ).
    lt_x = VALUE #( a = 1 ( b = 2 ) d = 7 ( b = 3 ) ).
    lt_x = VALUE #( a = 1
                    ( )
                    ( ) ).
    lt_x = VALUE #( a = 1
                    ( b = get( ) )
                    ( b = get( ) ) ).
    INSERT LINES OF VALUE zt_lines( a = 1
                                    ( b = 2 )
                                    ( b = 3 ) ) INTO TABLE lt_x.
    DATA(lt_more) = VALUE zt_lines( a = 1
                                    c = lv_a
                                    ( )
                                    ( )
                                    ( ) ).
    " a VALUE inside a row: the outer one first, the inner one in the next pass
    lt_x = VALUE #( a = 1
                    ( b = VALUE #( c = 1
                                   ( d = 2 )
                                   ( d = 3 ) ) )
                    ( b = 2 ) ).

    " kept: calls, expressions, FOR, other literals, a commented-out row
    lt_x = VALUE #( ( a = lv_a b = get( ) )
                    ( a = lv_a b = get( ) ) ).
    lt_x = VALUE #( ( a = VALUE #( ) b = 1 )
                    ( a = VALUE #( ) b = 2 ) ).
    lt_x = VALUE #( FOR i = 1 UNTIL i > 2
                    ( a = i b = 1 )
                    ( a = i b = 1 ) ).
    lt_x = VALUE #( ( a = 'x' b = 2 )
                    ( a = 'X' b = 3 ) ).
    lt_x = VALUE #( ( a = 1 b = 2 )
*                   ( a = 2 b = 3 )
                    ( a = 1 b = 4 ) ).
    lt_x = VALUE #( ( a = 1 ) ).
  ENDMETHOD.
ENDCLASS.
