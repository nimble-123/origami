DATA(lv_count) = lines( mt_items ).
mt_items = VALUE #( ( id = 1 ) ).
SELECT STRING_AGG( name, ',' ) FROM t INTO @DATA(agg).
SELECT var, median FROM t INTO TABLE @lt.
ls_new = CORRESPONDING #( BASE ( in ) src ).
MOVE a TO b PERCENTAGE 50 RIGHT.
ADD a THEN b UNTIL c GIVING d.
ADD a TO b GIVING c.
CLEAR a WITH b IN BYTE MODE.
REPLACE 'a' WITH b INTO c.
TRANSLATE c USING mask.
OVERLAY c WITH d ONLY 'ab'.
ASSIGN a TO <fs> CASTING TYPE HANDLE h.
lo->put( EXPORTING importing = 1 ).
lo->put( ##needed EXPORTING a = 1 ).
lo->put( EXPORTING ##needed a = 1 ).
x = itab[ KEY ('SK') INDEX 1 ].
CLASS-EVENTS e EXPORTING VALUE(p) TYPE i.
INSERT INTO t VALUES @row.
UPDATE t FROM TABLE @it INDICATORS SET STRUCTURE s.
SELECT a FROM t EXCEPT SELECT a FROM u INTO TABLE @DATA(r).
