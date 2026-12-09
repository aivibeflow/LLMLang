{ let mode : U8 = match slice :: len (args) { 0 => 0 , 1 if & args [0] [..] == b"project-call" => 1 , 4 if & args [0] [..] == b"project-guard" => 2 , 4 if & args [0] [..] == b"project-helper" => 3 , 
        8 if &args[0][..] == b"project-frame" => 4,
        8 if &args[0][..] == b"project-span-helper" => 5,
        
        12 if &args[0][..] == b"project-validator" => 6,
        
        6 if &args[0][..] == b"project-emitter" => 7,
        
        5 if &args[0][..] == b"project-launch" => 8,
        
        6 if &args[0][..] == b"project-projector" => 9,
        
        6 if &args[0][..] == b"project-validator-projector" => 10,
        6 if &args[0][..] == b"project-launcher-projector" => 11,
        9 if &args[0][..] == b"project-v24-module" => 12,
        9 if &args[0][..] == b"project-v24-support" => 13,
    
    
    
    
    
 _ => return 1 , } ; 
    if mode == 0 { return bootstrap_scalar::run_frame() as I32; }
    if (mode == 12 || mode == 13) && (&args[1][..] != b"47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37" || &args[2][..] != b"bootstrap_scalar" || &args[6][..] != b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f" || &args[7][..] != b"01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661" || &args[8][..] != b"8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c") { return 1; }
    let mut input = match stdlib :: io :: stdin () { Ok (file) => file , Err (_) => return 2 , } ; 
        let mut buffer = [0_u8; 125129];
        let limit: Usize = match mode { 12 | 13 => 125129, 11 => 98305, 9 | 10 => 16385, 7 => 12289, 6 | 8 => 8193, _ => 1285 };
 let mut used : Usize = 0 ; loop { match stdlib :: io :: read (& mut input , & mut buffer[used..limit]) { Ok (Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47 :: Bytes (count)) => { used += count as Usize ; if used == limit { return 1 ; } } Ok (Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47 :: Eof) => break , Err (Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7 :: Interrupted) => continue , _ => return 2 , } } let bytes = & buffer [.. used] ; let no_callee = 255_u8 ; let output = 
    if mode == 13 {
        let digest = v24_digest(bytes);
        let mut selector = &b""[..];
        let mut index: Usize = 0;
        while index < V24_SUPPORT_ROWS.len() {
            let row = V24_SUPPORT_ROWS[index];
            if &args[3][..] == row.0 && &args[4][..] == row.1 && &digest[..] == row.2
                && &args[5][..] == row.3 {
                selector = row.4;
                break;
            }
            index += 1;
        }
        if slice::len(selector) == 0 { return 1; }
        lower_authenticated_source(bytes, selector)
    } else if mode == 12 && (&args[3][..] == b"d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb" || &args[3][..] == b"820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1") {
        let admitted = v24_policy_bytes(&args, bytes);
        if slice::len(&admitted[..]) == 0 { return 1; }
        if &args[3][..] == b"820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1" {
            let mut pins = stdlib::to_vec(&args[3][..]);
            stdlib::extend_from_slice(pins, &args[4][..]);
            stdlib::extend_from_slice(pins, &args[5][..]);
            v24_lower_full(&admitted[..], &pins[..])
        } else {
            let start = field_end(&admitted[..], 0);
            let end = field_end(&admitted[..], start);
            if end > slice::len(&admitted[..]) || end < start + 4 { return 1; }
            lower_authenticated_source(&admitted[start + 4..end], b"(args: LaunchArgs) -> ExitStatus")
        }
    } else if mode == 12 && &args[3][..] != b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc" {
        let digest = v24_digest(bytes);
        let selected = match &args[3][..] {
            b"085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\xba\x66\xdc\x3e\xc2\x60\x50\x14\x45\x16\x43\x41\x0c\x96\x27\xdf\x57\x36\x01\x22\xd0\xb6\x23\xd7\x8d\xb9\xbc\x5b\xb9\x1e\x45\x08",
            b"3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"0b278535301d983e02c18b5d1786248d2246c59c4988b98329a8dbe9ee35d546" && &digest[..] == b"\x2b\x91\x91\x3e\x34\xdb\x47\x85\x15\x72\x53\x8f\xcc\xee\x64\xb4\x46\x7d\xe2\x86\x3d\x50\x8a\xa3\x29\xad\x05\x9f\xf9\x54\x69\xb8",
            b"40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"0a087b295b63a1c0d03b097c9430bd1dd7a7661a4215035fc01f583fd255f898" && &digest[..] == b"\x99\x56\x41\x48\x30\x77\x64\x95\x83\xc6\xad\xdf\xec\xb8\xd4\x0d\xcd\x10\xa2\xde\x14\x74\x19\x60\x92\x9d\x4f\xb8\x1b\xe6\x7c\x5a",
            b"407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"a4bb24bbfe4f2e76d73db2ddb130004a7cd912f15879f92221fa48160b2aa880" && &digest[..] == b"\xc6\x06\xff\x3e\xbc\xd0\x81\xbd\x29\xc4\x30\xfa\x44\x59\xc8\x5a\x05\xa7\xfa\xe3\xef\xab\xbc\x5c\x94\x5a\x50\x54\x8d\x9e\x95\xb5",
            b"460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5" && &digest[..] == b"\xc5\xa6\xa3\xcd\x13\xaa\x37\x83\x7b\x9f\x7f\x70\x59\x4a\x7a\xc8\x6c\xb7\x97\x3f\x34\x19\x80\x24\x83\x59\x23\xb1\x85\x14\x01\x97",
            b"5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"06628e673b26c4b5b3cba64f573e18b11606b7cf83a4cf640fd44a1536118557" && &digest[..] == b"\x48\xd4\x70\xd5\x73\x33\x2c\xdc\xfc\x2f\xff\xc2\x42\xc8\x92\x02\x2f\x6d\x35\xb5\x7d\x72\x50\x5d\x62\x01\xf2\x4d\x0a\x2d\x0e\xf4",
            b"557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a" && &digest[..] == b"\xc9\xd5\x28\x16\x7a\xc2\x83\x06\x76\x8b\x55\x2a\x56\xb9\x9b\x3e\x25\x98\x60\x97\xe6\xe7\x7d\x32\x5b\x2c\x4b\x11\xc2\xc4\xec\x8b",
            b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c81df1536bec763ef36b41c3a98ebf61408057bfc6a6a4ad6819998c09c129d5" && &digest[..] == b"\xd9\xd6\x99\x32\x0a\x69\x59\x15\x70\x0d\x19\x0b\x0d\x24\xe9\x2d\xd1\x3c\xd8\x3a\x08\xc9\x79\x53\x55\x60\x0a\x08\xb9\x4e\x9e\xb4",
            b"5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"898739562069dd379a4e74879a1760568ebee3757c9ac7d49760e24b8bf91fb6" && &digest[..] == b"\x31\x51\x5b\x1f\x05\x49\xb9\xf9\xb3\x9d\xe5\xf3\x5a\x0c\xfd\x64\x25\x1c\xb0\xdf\x24\x59\xb5\x4e\x6e\x1c\xd9\x96\xeb\x5b\x8b\x2d",
            b"5dad93959202b6b098b93e5258a0e90de7b3e59100b7d8cface773361a6df48f" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"383c79c6720b77120dee63c21b27b1b4ca0d89fbc854a8e39d25dcf6d595e999" && &digest[..] == b"\x3a\x0d\xbf\x69\xb8\x35\x51\x58\xf8\x34\xed\xe0\xb3\x78\x98\x40\xc7\xbb\x87\xd7\x16\x46\x22\xcd\x3b\xde\x7a\x3a\x18\xdf\x03\x80",
            b"64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\xe2\xd5\x52\x8f\x69\x28\xda\xaa\xcf\xc8\xcf\x51\x7a\x1f\xe0\x4f\x17\x1d\x8c\xca\x72\xc5\xb0\x41\x1e\x1f\x16\x05\x87\x75\x54\xe7",
            b"6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c09078172543df0d95aa31f10877c1047b1ad759fd4c5619368887624a940fb3" && &digest[..] == b"\xb4\xec\xb2\xeb\x99\x03\x15\x06\xaa\x34\x9b\xeb\x54\x58\x9c\x47\x9e\x82\xcd\x71\xcf\x9e\xce\x03\x4f\x61\x87\xff\x9e\xe0\x7e\xa1",
            b"71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"3dca43e6820db208e19bf26aa4c41d82a2e4b43db496ddd1b48145886cb73b84" && &digest[..] == b"\xf5\xd5\x3c\x95\x41\xc2\xc6\x3a\x56\x7b\xbe\x39\xe4\x0d\x7c\x23\xfd\xd9\xa9\x72\x20\x9c\x99\x97\x9c\x21\xad\xaa\x9c\xbb\x26\xa9",
            b"747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"e871babd0cd392c1fb91ab2579242d84feceab67567af3152cf2745ea3e366a6" && &digest[..] == b"\x9b\xd1\xae\x5a\x2e\x24\x1f\xf5\xdb\xe3\x88\x67\x25\xa8\x10\xfd\x3b\x60\x63\xeb\x83\x7c\x9c\x3c\x1c\xa4\xcd\x78\xdb\xd6\x63\x4e",
            b"80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"b65bd87576b56e8e4c4add79ebf2339745874bb2c56504f8ec43ff544f94125f" && &digest[..] == b"\xa0\x72\xff\xa9\x6d\x5b\x31\xb2\xbc\x60\x8e\xd7\xf9\xcb\x48\x43\xd7\x70\x68\x8c\xe5\xc1\x14\x23\x10\xe5\x24\x1d\xb1\x5e\x71\xbc",
            b"8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"e9737d97e5711b93bb9bbdf1017442bd469197847a89ac41e57ed0efc8fbe3e6" && &digest[..] == b"\xb6\x99\xc2\xf0\x58\xdb\x1d\x05\x8f\xc9\xcb\xf0\x2c\x6c\xa8\xba\x39\x10\x23\xdf\x9a\xab\x86\xc1\x92\x2e\x81\xc3\x52\x6a\x5f\xa7",
            b"8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c6e8084a63736d84ef835807d674ef4efa90233aeec767b0a4e60f203b16f88a" && &digest[..] == b"\x75\x34\x4e\x0f\xf4\x79\x69\xea\xa2\xab\xa4\x9a\xd2\xfd\x22\x23\xe3\x38\xb2\xb8\x17\x59\x18\x87\x9f\x97\x83\xa6\xce\x3f\x47\xad",
            b"8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"83299827cf2d043bcf0045720fa34cdd81dbfaa4b1f35ef87e39619e6762e939" && &digest[..] == b"\xa9\x5b\x86\x1d\x5a\x8a\x44\xe6\x9a\xe4\x60\xc9\xc3\x2c\x5b\x7c\x0d\x0a\x63\xe2\x1e\x70\xd6\x87\x3f\x6a\x0d\x56\x1f\x91\xd3\x83",
            b"a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"d4759e6aaf91a12e1a979067ac3fd110e9fb09f83456b08a746e022d2e63a209" && &digest[..] == b"\xdf\xed\x19\x59\xb3\xa8\x9c\xb4\x2a\xea\x5c\x15\xac\xd3\x6c\x4a\x23\xed\xc7\x3f\x66\xd0\x9c\x6f\x4b\x46\xd4\x9f\xbb\xb7\xac\x7b",
            b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\x3f\xce\x02\x91\x34\xda\x53\x5d\xd0\x36\xde\xce\x17\x15\x1e\x2b\x02\x37\xbd\x73\xed\xee\x48\x7c\x3c\xed\x2f\x80\xa0\xa7\xe3\x84",
            b"b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5" && &digest[..] == b"\x5c\xde\x5c\x90\x04\x5a\xa6\x58\xc3\xd3\xba\x26\xf5\x1f\xf9\xaa\x24\x8a\x82\x4c\x2f\x4d\xf2\xb7\xae\x02\xf8\x2d\x9c\x10\x55\xfc",
            b"b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"1e71f06a23515010741d289a12488139666eb52e5163680d8033a930cc5f9bca" && &digest[..] == b"\x07\x01\x3e\x09\xdf\xca\xd0\x72\x2d\x37\xff\x90\x84\x5c\xa8\xc9\x10\x27\x51\x33\x6a\x02\x2c\x74\x2a\x6a\xb3\x1f\x37\x35\x01\x29",
            b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8" && &digest[..] == b"\x75\x80\x02\xc3\x58\x88\x15\x08\x1d\x3f\xd1\x03\x99\x78\xb1\xb7\x34\xd4\xa2\x6a\xd9\xd2\x40\x20\xdc\x2e\x96\x01\x7b\xcf\x0b\x2b",
            b"bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\xa8\x88\x81\x3c\xc0\xde\xc9\xab\x73\x94\x0e\x1f\xfa\xa3\xea\x95\x25\xea\x73\xe1\xc5\x2b\xdd\xd1\xbd\x78\x4b\x17\xe7\xad\xb5\x9e",
            b"c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"28506ea30e1314d283abf03e44647c5cc51b54e178633c9c1c6a2e2c72dcdecb" && &digest[..] == b"\x8f\x6f\x5b\xf6\x87\xc2\x96\xd1\x19\xa6\xe9\xb9\x30\x97\xb2\x4a\xef\x6e\x3d\xc4\x84\xa1\x8c\x27\x23\xf0\x38\xbc\x33\xbd\xe1\xdf",
            b"cf609c00ca8770b2ad99ed9e0e00bbac91232ba58301ac35c69749160df75ce1" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"19406f536b6f06a18f44813d1057eb5407c5050f5a2941e396441bf35d368845" && &digest[..] == b"\xd0\x82\x88\xb3\x2f\xbf\xe1\xf3\x64\xd8\x8a\xe8\xea\xfa\xf9\x26\xc5\x49\xc8\x9b\x2f\xea\x7f\xcc\x8c\xf3\x53\xcb\x81\x4e\x28\xc7",
            b"d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\x25\xea\xa3\x44\xfe\x25\xe1\xca\xd2\x59\x15\xf8\xd9\xa3\x37\x87\x47\x86\xfe\x59\xab\x26\x74\x1d\xe1\x5a\xf6\x90\x06\x37\xc4\x75",
            b"dbde2abec20c3207e4e4362d71770c61f1497a5f84acae86f177f03a94e839e9" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"0d53421d29b0c1803633892ce957c782170b5d04eab88082aaebb70246fb8101" && &digest[..] == b"\x2f\xe3\x5e\x8d\x77\x18\x2c\x5b\x0b\x31\xbf\x60\xe4\x99\xa1\xed\x6a\x96\xfc\xc4\x79\x84\x68\x29\x9c\x69\x97\x02\x32\x50\xd6\xd5",
            b"e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de" => &args[4][..] == b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" && &args[5][..] == b"c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2" && &digest[..] == b"\x11\x64\x6b\x3b\x90\x2b\xce\x4a\x16\xf8\x9c\x60\xca\x47\x76\xe2\x1d\xf6\x5c\xcc\x12\x73\x47\xdc\xcb\xc5\x6e\xd2\x43\x9d\xe0\xf1",
            _ => false,
        };
        if !selected { return 1; }
        let mut offset: Usize = 0;
        let mut field: Usize = 0;
        let mut body = &b""[..];
        let mut signature = &b""[..];
        while field < 8 {
            let end = field_end(bytes, offset);
            if end > used || end < offset + 4 { return 1; }
            if field == 1 { body = &bytes[offset + 4..end]; }
            if field == 7 { signature = &bytes[offset + 4..end]; }
            offset = end;
            field += 1;
        }
        if offset != used { return 1; }
        let mut selector = stdlib::to_vec(b"");
        if !(&args[3][..] == b"d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb" || &args[3][..] == b"6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3" || &args[3][..] == b"b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af") {
            stdlib::extend_from_slice(selector, &args[3][..]);
            stdlib::extend_from_slice(selector, b" ");
        }
        stdlib::extend_from_slice(selector, signature);
        lower_authenticated_source(body, &selector[..])
    } else if mode == 12 {
        if &args[3][..] != b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc" || &args[4][..] != b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
            || &args[5][..] != b"6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585" { return 1; }
        let projected = call("6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", bytes,
                             &args[3][..], &args[4][..], &args[5][..], b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c", true);
        if slice::len(&projected[..]) <= 13 || &projected[..13] != b"fn field_end(" { return 1; }
        let mut linked = stdlib::to_vec(b"fn llmlang_source_d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc(");
        stdlib::extend_from_slice(linked, &projected[13..]);
        linked
    } else if mode >= 4 {
        let mut links = stdlib::to_vec(b"");
        let mut argument: Usize = 4;
        let argc = slice::len(args);
        while argument < argc {
            let pin = &args[argument][..];
            if slice::len(pin) != 64 { return 1; }
            stdlib::extend_from_slice(links, pin);
            argument += 1;
        }
        let source_mode = match mode { 8 => 4_u8, 7 => 3_u8, 6 => 2_u8, _ => 1_u8 };
        let portable_leaf = mode == 9 && (&args[1][..] == b"d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc" || &args[1][..] == b"abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338");
        let projected = if mode == 10 || mode == 11 || portable_leaf {
        call("6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", bytes, &args[1][..], &args[2][..], &args[3][..], &links[..], mode == 11 || portable_leaf)
    } else if mode == 9 {
            call("557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", bytes, &args[1][..], &args[2][..], &args[3][..], &links[..])
        } else {
            call("3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", bytes,
            &args[1][..], &args[2][..], &args[3][..], source_mode, &links[..])
        };
        if mode == 5 {
            call("747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868", "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509", &projected[..], &args[1][..], &args[2][..])
        } else {
            projected
        }
    } else if mode == 2 || mode == 3 { let projected = call ("3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5" , "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" , bytes , & args [1] [..] , & args [2] [..] , & args [3] [..] , 0_u8 , b"") ; if mode == 3 { call ("71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0" , "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" , & projected [..] , & args [1] [..] , & args [2] [..]) } else { projected } } else { call ("64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0" , "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509" , bytes) }  ; if slice :: len (& output [..]) == 0 { return 1 ; } let mut stdout = match stdlib :: io :: stdout () { Ok (file) => file , Err (_) => return 2 , } ; match stdlib :: io :: write_all (& mut stdout , & output [..]) { Ok (()) => 0 , Err (_) => 2 , } }