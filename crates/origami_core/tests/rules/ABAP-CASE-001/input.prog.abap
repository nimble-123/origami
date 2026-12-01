data(lv_count) = lines( mt_items ).
mt_items = value #( ( id = 1 ) ).
select string_agg( name, ',' ) from t into @data(agg).
select var, median from t into table @lt.
ls_new = corresponding #( base ( in ) src ).
move a to b percentage 50 right.
add a then b until c giving d.
add a to b giving c.
clear a with b in byte mode.
replace 'a' with b into c.
translate c using mask.
overlay c with d only 'ab'.
assign a to <fs> casting type handle h.
lo->put( exporting importing = 1 ).
lo->put( ##needed exporting a = 1 ).
lo->put( exporting ##needed a = 1 ).
x = itab[ key ('SK') index 1 ].
class-events e exporting value(p) type i.
insert into t values @row.
update t from table @it indicators set structure s.
select a from t except select a from u into table @data(r).
modify entity privileged zi_t update fields ( a ) with upd failed f.
modify entities forwarding privileged operations op_tab failed failed.
read entities in local mode operations op_tab result result.
modify entity zi_t execute a from k request request result r.
modify augmenting entity zi_t update from a relating to b by c.
get permissions forwarding privileged entity zi_t from k result r.
