# Third-party notices

These notices cover the AlterSift CLI and the separate F0 parser probe
for Linux x86_64 and macOS arm64. The CLI has not yet been packaged.
Before distributing a binary, reconcile these notices with the locked Rust
dependencies and the native code included in that build.

## CLI dependencies

The F3.1 workspace uses `clap` with `std`, `derive`, `help`, `usage` and
`error-context`, `serde` with `derive`, `serde-saphyr` with `deserialize` only,
`sha2` without default features for migration checksums and `libc` on Unix.
The CLI links the [native parser](#postgresql-parser) through
`altersift-parser`. The Linux x86_64 tree includes `core_detect`. The macOS
arm64 tree omits it.

The MIT permission, conditions and disclaimer reproduced under `pg_query`
below also apply to the following crates. The copyright lines come from
the license files in each crate archive.

| Crate | Version | Use | Copyright notice |
| --- | --- | --- | --- |
| clap | 4.6.10 | CLI | Copyright (c) Individual contributors |
| clap_builder | 4.6.10 | CLI | Copyright (c) Individual contributors |
| clap_lex | 1.1.2 | CLI | Copyright (c) Individual contributors |
| anstyle | 1.0.15 | CLI | Copyright (c) Individual contributors |
| clap_derive | 4.6.9 | Procedural macro | Copyright (c) Individual contributors |
| heck | 0.5.0 | Macro dependency | Copyright (c) 2015 The Rust Project Developers |
| proc-macro2 | 1.0.107 | Macro dependency | No separate copyright line |
| quote | 1.0.47 | Macro dependency | No separate copyright line |
| syn | 3.0.10 | Macro dependency | No separate copyright line |
| syn | 2.0.119 | Macro dependency | No separate copyright line |
| thiserror-impl | 1.0.69 | Procedural macro | No separate copyright line |
| unicode-ident | 1.0.27 | Macro dependency | No separate MIT copyright line. Additional Unicode notice below. |
| annotate-snippets | 0.12.18 | CLI | Copyright (c) Individual contributors |
| arraydeque | 0.5.1 | CLI | Copyright (c) 2018 Andy Lok <andylokandy@hotmail.com> |
| autocfg | 1.5.2 | Build dependency | Copyright (c) 2018 Josh Stone |
| block-buffer | 0.12.1 | CLI | Copyright (c) 2018-2025 The RustCrypto Project Developers |
| cfg-if | 1.0.5 | CLI | Copyright (c) 2014 Alex Crichton |
| core_detect | 1.0.0 | CLI on Linux x86_64 | Copyright (c) 2017-2020 The Rust Project Developers |
| cpufeatures | 0.3.1 | CLI | Copyright (c) 2020-2026 The RustCrypto Project Developers |
| crypto-common | 0.2.2 | CLI | Copyright (c) 2021-2026 RustCrypto Developers |
| digest | 0.11.3 | CLI | Copyright (c) 2017-2025 RustCrypto Developers · Copyright (c) 2017 Artyom Pavlov |
| encoding_rs | 0.8.44 | CLI | Copyright Mozilla Foundation |
| encoding_rs_io | 0.1.8 | CLI | Copyright (c) 2015 Andrew Gallant |
| granit-parser | 1.3.0 | CLI | Copyright (c) 2015 Chen Yuheng · Copyright (c) 2023 Ethiraric · Copyright (c) 2026 Bourumir Wyngs |
| hybrid-array | 0.4.15 | CLI | Copyright (c) 2022-2026 The RustCrypto Project Developers |
| libc | 0.2.191 | CLI | Copyright (c) The Rust Project Developers |
| multiversion_no_op | 1.0.0 | Procedural macro | Copyright Mozilla Foundation |
| num-traits | 0.2.19 | CLI | Copyright (c) 2014 The Rust Project Developers |
| rustversion | 1.0.23 | Procedural macro | No separate copyright line |
| scopeguard | 1.2.0 | CLI | Copyright (c) 2016-2019 Ulrik Sverdrup "bluss" and scopeguard developers |
| serde | 1.0.230 | CLI | No separate copyright line |
| serde-saphyr | 1.1.0 | CLI | No separate copyright line |
| serde_core | 1.0.230 | CLI | No separate copyright line |
| serde_derive | 1.0.230 | Procedural macro | No separate copyright line |
| sha2 | 0.11.3 | CLI | Copyright (c) 2016-2026 The RustCrypto Project Developers · Copyright (c) 2016 Artyom Pavlov · Copyright (c) 2009-2013 Mozilla Foundation · Copyright (c) 2006-2009 Graydon Hoare |
| simdutf8 | 0.1.5 | CLI | No separate copyright line |
| smallvec | 1.16.7 | CLI | Copyright (c) 2018 The Servo Project Developers |
| typenum | 1.20.1 | CLI | Copyright (c) 2014 Paho Lurie-Gregg |
| unicode-width | 0.2.3 | CLI | Copyright (c) 2015 The Rust Project Developers |

### granit-parser 1.3.0 · Inherited notices

```text
Inherited license notices:

Code up to and including commit `da52a68615f2ecdd6b7e4567019f280c433c1521` is licensed by Chen Yuheng under either of:
  - [Apache License, Version 2.0](.licenses/ChenYuheng-Apache) (http://www.apache.org/licenses/LICENSE-2.0)
  - [MIT License](.licenses/ChenYuheng-MIT) (http://opensource.org/licenses/MIT)

Code modifications starting with commit `1d71a23b151dcc12b289d0f06d8207dd9c764216` (included) are licensed by Ethiraric under either of:
  - [Apache License, Version 2.0](.licenses/Ethiraric-Apache) (http://www.apache.org/licenses/LICENSE-2.0)
  - [MIT License](.licenses/Ethiraric-MIT) (http://opensource.org/licenses/MIT)

granit-parser modification notice:

Modifications after commit `825edf857426d034954523fed19599635cbb5043` are Copyright (c) 2026 Bourumir Wyngs and licensed under MIT OR Apache-2.0.

Redistributions of this Work must include all inherited and new license notices, including the notices for Chen Yuheng, Ethiraric, and Bourumir Wyngs.
```

### encoding_rs 0.8.44 · WHATWG data

```text
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

### unicode-ident 1.0.27 · Unicode-3.0

```text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
```

## PostgreSQL parser

The reviewed [pg_query 6.1.1 archive](https://crates.io/crates/pg_query/6.1.1)
has SHA-256 `6ca6fdb8f9d32182abf17328789f87f305dd8c8ce5bf48c5aa2b5cffc94e1c04`.
Its [build script](https://github.com/pganalyze/pg_query.rs/blob/66eb7becea1a40e315fee3f90197a35a89d20c25/build.rs)
compiles a static library from libpg_query, parts of PostgreSQL, generated
protobuf code, protobuf-c and xxHash. The notices below cover the parser
sources independently of any PostgreSQL server image used during testing.

## Rust libraries in the CLI parser and F0 packaging rehearsal

The parser's runtime dependencies match on both targets. The CLI uses
the workspace [lockfile](Cargo.lock). The separate F0 rehearsal used
a temporary lockfile with SHA-256
`728b34f2c3ee4b525d60c628af06976c076b23d9d1c00fca50f17948ea5cac1a`.
The Apache License 2.0 for `prost` and its procedural macro `prost-derive`
(both 0.13.5) is included in `LICENSE`.

The MIT permission, conditions and disclaimer reproduced below for
`pg_query` also apply to the following crates. Their individual notices
are preserved here.

| Crate | Version | Copyright notice in the MIT license |
| --- | --- | --- |
| bytes | 1.12.2 | Copyright (c) 2018 Carl Lerche |
| either | 1.19.0 | Copyright (c) 2015 |
| itertools | 0.10.5 | Copyright (c) 2015 |
| memchr | 2.8.4 | Copyright (c) 2015 Andrew Gallant |
| itoa | 1.0.19 | No separate copyright line |
| serde | 1.0.230 | No separate copyright line |
| serde_core | 1.0.230 | No separate copyright line |
| serde_json | 1.0.157 | No separate copyright line |
| thiserror | 1.0.69 | No separate copyright line |
| zmij | 1.0.23 | No separate copyright line |

## pg_query 6.1.1 · MIT

[Rust binding license](https://github.com/pganalyze/pg_query.rs/blob/66eb7becea1a40e315fee3f90197a35a89d20c25/LICENSE)

```text
MIT License

Copyright (c) 2021 Paul Mason <paul@form1.co.nz>
Copyright (c) 2021-2023, Duboce Labs, Inc. (pganalyze) <team@pganalyze.com>
All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## libpg_query 6.1.0 · BSD-3-Clause

[Library license](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/LICENSE) and [upstream attribution](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/README.md#license).
The README extends the Duboce Labs attribution through 2025.

```text
Copyright (c) 2016-2025, Duboce Labs, Inc. (pganalyze) <team@pganalyze.com>

Copyright (c) 2015, Lukas Fittl <lukas@fittl.com>
Copyright (c) 2016-2023, Duboce Labs, Inc. (pganalyze) <team@pganalyze.com>
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice,
this list of conditions and the following disclaimer in the documentation
and/or other materials provided with the distribution.

* Neither the name of pg_query nor the names of its contributors may be used
to endorse or promote products derived from this software without specific
prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

## PostgreSQL 17.4 · PostgreSQL License

[PostgreSQL 17.4 license](https://github.com/postgres/postgres/blob/REL_17_4/COPYRIGHT)
with additional attributions from the bundled sources and README.

```text
Portions Copyright (c) 1996-2023, The PostgreSQL Global Development Group
Portions Copyright (c) 1996-2024, PostgreSQL Global Development Group
Portions Copyright (c) 1987, 1993, 1994
The Regents of the University of California.  All rights reserved.

PostgreSQL Database Management System
(formerly known as Postgres, then as Postgres95)

Portions Copyright (c) 1996-2025, PostgreSQL Global Development Group

Portions Copyright (c) 1994, The Regents of the University of California

Permission to use, copy, modify, and distribute this software and its
documentation for any purpose, without fee, and without a written agreement
is hereby granted, provided that the above copyright notice and this
paragraph and the following two paragraphs appear in all copies.

IN NO EVENT SHALL THE UNIVERSITY OF CALIFORNIA BE LIABLE TO ANY PARTY FOR
DIRECT, INDIRECT, SPECIAL, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, INCLUDING
LOST PROFITS, ARISING OUT OF THE USE OF THIS SOFTWARE AND ITS
DOCUMENTATION, EVEN IF THE UNIVERSITY OF CALIFORNIA HAS BEEN ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.

THE UNIVERSITY OF CALIFORNIA SPECIFICALLY DISCLAIMS ANY WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY
AND FITNESS FOR A PARTICULAR PURPOSE.  THE SOFTWARE PROVIDED HEREUNDER IS
ON AN "AS IS" BASIS, AND THE UNIVERSITY OF CALIFORNIA HAS NO OBLIGATIONS TO
PROVIDE MAINTENANCE, SUPPORT, UPDATES, ENHANCEMENTS, OR MODIFICATIONS.
```

## protobuf-c 1.4.0 · BSD-2-Clause

[vendor/protobuf-c/protobuf-c.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/vendor/protobuf-c/protobuf-c.c) and
[vendor/protobuf-c/protobuf-c.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/vendor/protobuf-c/protobuf-c.h)

```text
Copyright (c) 2008-2015, Dave Benson and the protobuf-c authors.
Copyright (c) 2008-2018, Dave Benson and the protobuf-c authors.
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

    * Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

    * Redistributions in binary form must reproduce the above
copyright notice, this list of conditions and the following disclaimer
in the documentation and/or other materials provided with the
distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## xxHash 0.8.0 · BSD-2-Clause

[vendor/xxhash/xxhash.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/vendor/xxhash/xxhash.c) and
[vendor/xxhash/xxhash.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/vendor/xxhash/xxhash.h)

```text
Copyright (C) 2012-2020 Yann Collet

BSD 2-Clause License (https://www.opensource.org/licenses/bsd-license.php)

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are
met:

   * Redistributions of source code must retain the above copyright
     notice, this list of conditions and the following disclaimer.
   * Redistributions in binary form must reproduce the above
     copyright notice, this list of conditions and the following disclaimer
     in the documentation and/or other materials provided with the
     distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
"AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT
OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## PostgreSQL snprintf and sort template · BSD-3-Clause

[src/postgres/src_port_snprintf.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/src_port_snprintf.c) and
[src/postgres/include/lib/sort_template.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/include/lib/sort_template.h)

```text
Copyright (c) 1983, 1995, 1996 Eric P. Allman
Copyright (c) 1988, 1993
    The Regents of the University of California.  All rights reserved.
Portions Copyright (c) 1996-2024, PostgreSQL Global Development Group
Copyright (c) 1992, 1993
      The Regents of the University of California.  All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
1. Redistributions of source code must retain the above copyright
      notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright
      notice, this list of conditions and the following disclaimer in the
      documentation and/or other materials provided with the distribution.
3. Neither the name of the University nor the names of its contributors
      may be used to endorse or promote products derived from this software
      without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE REGENTS AND CONTRIBUTORS ``AS IS'' AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED.  IN NO EVENT SHALL THE REGENTS OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
SUCH DAMAGE.
```

## OpenBSD strlcpy · ISC

[src/postgres/src_port_strlcpy.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/src_port_strlcpy.c)

```text
Copyright (c) 1998 Todd C. Miller <Todd.Miller@courtesan.com>

Permission to use, copy, modify, and distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
```

## fasthash · MIT

[src/postgres/include/common/hashfn_unstable.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/include/common/hashfn_unstable.h)

```text
Copyright (C) 2012 Zilong Tan (eric.zltan@gmail.com)

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation
files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use, copy,
modify, merge, publish, distribute, sublicense, and/or sell copies
of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS
BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Regular expression interface · Henry Spencer

[src/postgres/include/regex/regex.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/include/regex/regex.h)

```text
Copyright (c) 1998, 1999 Henry Spencer.  All rights reserved.

Development of this software was funded, in part, by Cray Research Inc.,
UUNET Communications Services Inc., Sun Microsystems Inc., and Scriptics
Corporation, none of whom are responsible for the results.  The author
thanks all of them.

Redistribution and use in source and binary forms -- with or without
modification -- are permitted for any purpose, provided that
redistributions in source form retain this entire copyright notice and
indicate the origin and nature of any modifications.

I'd appreciate being given credit for this package in the documentation
of software which uses it, but that is not a requirement.

THIS SOFTWARE IS PROVIDED ``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES,
INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY
AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL
HENRY SPENCER BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS;
OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY,
WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR
OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF
ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

## GNU Bison 2.3 parser skeletons · GPL-2.0-or-later WITH Bison-exception-2.2

The generated SQL and PL/pgSQL parsers and their headers carry the following
notice. The planned CLI consumes SQL and does not generate parsers.

- [src/postgres/src_backend_parser_gram.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/src_backend_parser_gram.c)
- [src/postgres/src_pl_plpgsql_src_pl_gram.c](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/src_pl_plpgsql_src_pl_gram.c)
- [src/postgres/include/gram.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/include/gram.h)
- [src/postgres/include/pl_gram.h](https://github.com/pganalyze/libpg_query/blob/1c1a32ed2f4c7799830d50bf4cb159222aafec48/src/postgres/include/pl_gram.h)

```text
Copyright (C) 1984, 1989, 1990, 2000, 2001, 2002, 2003, 2004, 2005, 2006
Free Software Foundation, Inc.

This program is free software; you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation; either version 2, or (at your option)
any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with this program; if not, write to the Free Software
Foundation, Inc., 51 Franklin Street, Fifth Floor,
Boston, MA 02110-1301, USA.

As a special exception, you may create a larger work that contains
part or all of the Bison parser skeleton and distribute that work
under terms of your choice, so long as that work isn't itself a
parser generator using the skeleton or a modified version thereof
as a parser skeleton.  Alternatively, if you modify or redistribute
the parser skeleton itself, you may (at your option) remove this
special exception, which will cause the skeleton and the resulting
Bison output files to be licensed under the GNU General Public
License without this special exception.

This special exception was added by the Free Software Foundation in
version 2.2 of Bison.
```
