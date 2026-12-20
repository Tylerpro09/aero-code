create schema if not exists aero;
revoke all on schema aero from public,anon,authenticated;
create table aero.samples (
 d date not null default (now() at time zone 'utc')::date,
 session_hash text not null, ver text not null, tabs int not null,
 metric text not null, val double precision not null, received timestamptz default now(),
 primary key(d,session_hash,ver,tabs,metric)
);
create index samples_time on aero.samples(received);
create table aero.archive(d date, ver text,tabs int,metric text,stats jsonb,primary key(d,ver,tabs,metric));
create table aero.settings(key_hash text not null);
create table aero.benchmarks(id text primary key, payload jsonb not null);
create table aero.audit(at timestamptz default now(),action text);
revoke all on all tables in schema aero from public,anon,authenticated;
create view aero.daily as
with a as (select d,ver,tabs,metric,count(*) n,avg(val) m,stddev_samp(val) sd,variance(val) variance,
percentile_cont(array[0.01,0.05,0.1,0.25,0.5,0.75,0.9,0.95,0.99]) within group(order by val) p
from aero.samples group by d,ver,tabs,metric having count(*)>=10)
select d,ver,tabs,metric,jsonb_build_object('n',n,'mean',m,'sd',sd,'variance',variance,'median',p[5],
'iqr',p[6]-p[4],'p01',p[1],'p05',p[2],'p10',p[3],'p25',p[4],'p50',p[5],'p75',p[6],'p90',p[7],'p95',p[8],'p99',p[9],
'ci95',array[m-1.96*sd/sqrt(n),m+1.96*sd/sqrt(n)]) stats from a;
create function aero.cleanup() returns void language plpgsql security definer set search_path='' as $$
begin
insert into aero.archive select * from aero.daily where d<(now() at time zone 'utc')::date on conflict do nothing;
delete from aero.samples where received<now()-interval '7 days';
delete from aero.archive where d<(now() at time zone 'utc')::date-365;
end $$;
create function public.aero_metrics(secret text,op text,body jsonb default '[]') returns jsonb
language plpgsql security definer set search_path='' as $$
declare r jsonb; answer jsonb;
begin
if not exists(select 1 from aero.settings where key_hash=encode(sha256(convert_to(secret,'UTF8')),'hex')) then raise exception 'forbidden'; end if;
if op='write' then
 for r in select value from jsonb_array_elements(body) loop
 insert into aero.samples(session_hash,ver,tabs,metric,val)
 select encode(sha256(convert_to((now() at time zone 'utc')::date::text || (r->>'session'),'UTF8')),'hex'),r->>'version',(r->>'tabs')::int,key,value::float8 from jsonb_each_text(r->'metrics')
 on conflict do nothing;
 end loop;
 return '{"ok":true}';
elsif op='admin' then
 insert into aero.audit(action) values('status');
 return jsonb_build_object('rows',(select count(*) from aero.samples),'bytes',pg_total_relation_size('aero.samples'),'last_minute',(select count(*) from aero.samples where received>now()-interval '60 seconds'));
elsif op='benchmark' then
 for r in select value from jsonb_array_elements(body) loop
 insert into aero.benchmarks values(encode(sha256(convert_to(r::text,'UTF8')),'hex'),r) on conflict do nothing;
 end loop;
 insert into aero.audit(action) values(op);
 return '{"ok":true}';
elsif op='benchmarks' then
 select jsonb_agg(payload) into answer from aero.benchmarks;
elsif op='read' then
 select jsonb_agg(stats||jsonb_build_object('date',d,'version',ver,'tabs',tabs,'metric',metric) order by d desc) into answer
 from (select * from aero.archive union all select * from aero.daily a where not exists(select 1 from aero.archive b where (a.d,a.ver,a.tabs,a.metric)=(b.d,b.ver,b.tabs,b.metric))) s;
else raise exception 'bad operation';end if;
return coalesce(answer,'[]'::jsonb);
end $$;
revoke all on function public.aero_metrics(text,text,jsonb) from public,authenticated;
grant execute on function public.aero_metrics(text,text,jsonb) to anon;
create extension if not exists pg_cron;
select cron.schedule('aero-retention','15 * * * *','select aero.cleanup()');
