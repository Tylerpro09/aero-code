-- Aero Sync, borrador sin desplegar. Solo para un proyecto de Supabase separado.
-- El cliente debe cifrar los contenidos antes de enviarlos. No admite contraseñas.
begin;
create table public.aero_sync_items (
 owner_id uuid not null default auth.uid() references auth.users(id) on delete cascade,
 profile_id uuid not null,
 category text not null check (category in ('bookmarks','settings','history','tabs','theme')),
 item_id uuid not null,
 revision bigint not null default 1,
 change_id bigint generated always as identity,
 ciphertext bytea,
 removed boolean not null default false,
 primary key(owner_id,profile_id,category,item_id),
 check ((removed and ciphertext is null) or (not removed and ciphertext is not null and octet_length(ciphertext) between 16 and 1048576))
);
create index aero_sync_changes on public.aero_sync_items(owner_id,profile_id,change_id);
alter table public.aero_sync_items enable row level security;
revoke all on public.aero_sync_items from public,anon,authenticated;
grant select,delete on public.aero_sync_items to authenticated;
grant insert(profile_id,category,item_id,ciphertext,removed) on public.aero_sync_items to authenticated;
grant update(ciphertext,removed) on public.aero_sync_items to authenticated;
create policy own_aero_items on public.aero_sync_items for all to authenticated
 using ((select auth.uid())=owner_id) with check ((select auth.uid())=owner_id);
create function public.aero_sync_version() returns trigger language plpgsql set search_path='' as $$
begin
 new.revision := old.revision+1;
 new.change_id := nextval(pg_get_serial_sequence('public.aero_sync_items','change_id')::regclass);
 return new;
end
$$;
revoke all on function public.aero_sync_version() from public,anon,authenticated;
create trigger aero_sync_increment before update on public.aero_sync_items
 for each row execute function public.aero_sync_version();
grant usage on sequence public.aero_sync_items_change_id_seq to authenticated;
commit;
