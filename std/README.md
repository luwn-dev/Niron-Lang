# Niron source modules

Run `niron test std/tests.nrn` from the repository root or the extracted SDK. Use the Cranelift backend for these modules. The scalar C backend lacks collections and records. Imports resolve relative to the importing file. For a program next to the `std` directory use the following paths.

```text
import "std/int_map.nrn" as dict
import "std/byte_arena.nrn" as arena

fn main
    var m = dict.create()
    dict.put(m, 7, 42)
    match dict.get(m, 7)
        Found(value)
            print(value)
        _
            print("lookup failed")
    var pool = arena.create(64)
    match arena.allocate(pool, 16)
        Allocated(part)
            print(part.size)
        _
            print("allocation failed")
```

## Integer map

Use `create()` to obtain an empty map. Keys and values span the full signed Int range. Both `get` and `remove` return `Found(value)` or `Missing`. A successful `put` returns `Inserted` or `Replaced(previous)`. The sorted alternating key/value list supports logarithmic lookup and replacement. Insertion and removal can shift a linear number of elements. Keep the backing field untouched. An odd list length yields `InvalidStorage`, but the module does not check ordering after direct field edits.

## Byte arena

`create(limit)` sets a logical byte limit. `allocate(pool, count)` appends zeroed bytes and returns `Allocated(range)`, including for count zero. Negative counts yield `InvalidSize`, invalid limits yield `InvalidLimit`, and exceeding the remaining space yields `Full`. Allocation and reset take linear time. The runtime manages physical capacity separately and retains its own allocation-failure policy.

`read(pool, range, index)` returns `Value(byte)` and `write(pool, range, index, value)` returns `Stored` on success. Indices start at zero within the range. Invalid ranges or indices yield `OutOfBounds`, and writes outside 0–255 yield `InvalidByte`. A range holds offsets only. Keep it with its original arena and discard it after `reset(pool)`. A stale or forged range inside live storage may still address valid bytes. Reset clears logical length and does not guarantee secure erasure.

## Проверка и ограничения

Запустите `niron test std/tests.nrn` из корня проекта или распакованного SDK. Пути импорта отсчитываются от файла программы. Для модулей нужен Cranelift.

Словарь хранит отсортированные пары целых чисел. Поиск и замена занимают логарифмическое время, вставка и удаление могут потребовать сдвига всех элементов. Не меняйте поле `pairs` напрямую. Ошибка `InvalidStorage` выявляет нечётную длину, порядок ключей после ручных изменений не проверяется.

Арена выделяет обнулённые диапазоны в растущем буфере. Лимит относится к числу используемых байтов. Вызовы чтения и записи проверяют весь диапазон и индекс внутри него. Диапазон хранит только смещение и размер. Используйте его лишь с исходной ареной до вызова `reset`. После повторного выделения старый диапазон может совпасть с новым. Сброс не гарантирует физического стирания данных.
