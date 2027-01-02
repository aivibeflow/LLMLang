function {:inline} magnitude(x: int): int { (if x < 0 then -x else x) }
function {:inline} quotient(a: int, b: int): int {
  (if b == 0 then 0 else
    (if (a < 0) != (b < 0) then -(magnitude(a) div magnitude(b))
     else magnitude(a) div magnitude(b)))
}


procedure body_function_6b8adc80ddcad87733abf3880241d27364317b41aa33711a4be8b288d57939ad(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  var tmp_8: int;
  var tmp_9: int;
  var tmp_10: int;
  var tmp_11: int;
  var tmp_12: int;
  var tmp_13: int;
  var tmp_14: int;
  var tmp_15: int;
  var tmp_16: int;
  var tmp_17: int;
  var tmp_18: int;
  var tmp_19: int;
  var tmp_20: int;
  var tmp_21: int;
  var tmp_22: int;
  var tmp_23: int;
  var tmp_24: int;
  var tmp_25: int;
  var tmp_26: int;
  var tmp_27: int;
  var tmp_28: int;
  var tmp_29: int;
  var tmp_30: int;
  var tmp_31: int;
  var tmp_32: int;
  var tmp_33: int;
  var tmp_34: int;
  var tmp_35: int;
  var tmp_36: int;
  var tmp_37: int;
  var tmp_38: int;
  var tmp_39: int;
  var tmp_40: int;
  var tmp_41: int;
  var tmp_42: int;
  var tmp_43: int;
  var tmp_44: int;
  var tmp_45: int;
  var tmp_46: int;
  var tmp_47: int;
  var tmp_48: int;
  var tmp_49: int;
  var tmp_50: int;
  var tmp_51: int;
  var tmp_52: int;
  var tmp_53: int;
  var tmp_54: int;
  var tmp_55: int;
  var tmp_56: int;
  var tmp_57: int;
  var tmp_58: int;
  var tmp_59: int;
  var tmp_60: int;
  var tmp_61: int;
  var tmp_62: int;
  var tmp_63: int;
  var tmp_64: int;
  var tmp_65: int;
  var tmp_66: int;
  var tmp_67: int;
  var tmp_68: int;
  var tmp_69: int;
  var tmp_70: int;
  var tmp_71: int;
  var tmp_72: int;
  var tmp_73: int;
  var tmp_74: int;
  var tmp_75: int;
  var tmp_76: int;
  var tmp_77: int;
  var tmp_78: int;
  var tmp_79: int;
  var tmp_80: int;
  var tmp_81: int;
  var tmp_82: int;
  var tmp_83: int;
  var tmp_84: int;
  var tmp_85: int;
  var tmp_86: int;
  var tmp_87: int;
  var tmp_88: int;
  var tmp_89: int;
  var tmp_90: int;
  var tmp_91: int;
  var tmp_92: int;
  var tmp_93: int;
  var tmp_94: int;
  var tmp_95: int;
  var tmp_96: int;
  var tmp_97: int;
  var tmp_98: int;
  var tmp_99: int;
  var tmp_100: int;
  var tmp_101: int;
  var tmp_102: int;
  var tmp_103: int;
  var tmp_104: int;
  var tmp_105: int;
  var tmp_106: int;
  var tmp_107: int;
  var tmp_108: int;
  var tmp_109: int;
  var tmp_110: int;
  var tmp_111: int;
  var tmp_112: int;
  var tmp_113: int;
  var tmp_114: int;
  var tmp_115: int;
  var tmp_116: int;
  var tmp_117: int;
  var tmp_118: int;
  var tmp_119: int;
  var tmp_120: int;
  var tmp_121: int;
  var tmp_122: int;
  var tmp_123: int;
  var tmp_124: int;
  var tmp_125: int;
  var tmp_126: int;
  var tmp_127: int;
  var tmp_128: int;
  var tmp_129: int;
  var tmp_130: int;
  var tmp_131: int;
  var tmp_132: int;
  var tmp_133: int;
  var tmp_134: int;
  var tmp_135: int;
  var tmp_136: int;
  var tmp_137: int;
  var tmp_138: int;
  var tmp_139: int;
  var tmp_140: int;
  var tmp_141: int;
  var tmp_142: int;
  var tmp_143: int;
  var tmp_144: int;
  var tmp_145: int;
  var tmp_146: int;
  var tmp_147: int;
  var tmp_148: int;
  var tmp_149: int;
  var tmp_150: int;
  var tmp_151: int;
  var tmp_152: int;
  var tmp_153: int;
  var tmp_154: int;
  var tmp_155: int;
  var tmp_156: int;
  var tmp_157: int;
  var tmp_158: int;
  var tmp_159: int;
  var tmp_160: int;
  var tmp_161: int;
  var tmp_162: int;
  var tmp_163: int;
  var tmp_164: int;
  var tmp_165: int;
  var tmp_166: int;
  var tmp_167: int;
  var tmp_168: int;
  var tmp_169: int;
  var tmp_170: int;
  var tmp_171: int;
  var tmp_172: int;
  var tmp_173: int;
  var tmp_174: int;
  var tmp_175: int;
  var tmp_176: int;
  var tmp_177: int;
  var tmp_178: int;
  var tmp_179: int;
  var tmp_180: int;
  var tmp_181: int;
  var tmp_182: int;
  var tmp_183: int;
  var tmp_184: int;
  var tmp_185: int;
  var tmp_186: int;
  var tmp_187: int;
  var tmp_188: int;
  var tmp_189: int;
  var tmp_190: int;
  var tmp_191: int;
  var tmp_192: int;
  var tmp_193: int;
  var tmp_194: int;
  var tmp_195: int;
  var tmp_196: int;
  var tmp_197: int;
  var tmp_198: int;
  var tmp_199: int;
  var tmp_200: int;
  var tmp_201: int;
  var tmp_202: int;
  var tmp_203: int;
  var tmp_204: int;
  var tmp_205: int;
  var tmp_206: int;
  var tmp_207: int;
  var tmp_208: int;
  var tmp_209: int;
  var tmp_210: int;
  var tmp_211: int;
  var tmp_212: int;
  var tmp_213: int;
  var tmp_214: int;
  var tmp_215: int;
  var tmp_216: int;
  var tmp_217: int;
  var tmp_218: int;
  var tmp_219: int;
  var tmp_220: int;
  var tmp_221: int;
  var tmp_222: int;
  var tmp_223: int;
  var tmp_224: int;
  var tmp_225: int;
  var tmp_226: int;
  var tmp_227: int;
  var tmp_228: int;
  var tmp_229: int;
  var tmp_230: int;
  var tmp_231: int;
  var tmp_232: int;
  var tmp_233: int;
  var tmp_234: int;
  var tmp_235: int;
  var tmp_236: int;
  var tmp_237: int;
  var tmp_238: int;
  var tmp_239: int;
  var tmp_240: int;
  var tmp_241: int;
  var tmp_242: int;
  var tmp_243: int;
  var tmp_244: int;
  var tmp_245: int;
  var tmp_246: int;
  var tmp_247: int;
  var tmp_248: int;
  var tmp_249: int;
  var tmp_250: int;
  var tmp_251: int;
  var tmp_252: int;
  var tmp_253: int;
  var tmp_254: int;
  var tmp_255: int;
  var tmp_256: int;
  var tmp_257: int;
  var tmp_258: int;
  var tmp_259: int;
  var tmp_260: int;
  var tmp_261: int;
  var tmp_262: int;
  var tmp_263: int;
  var tmp_264: int;
  var tmp_265: int;
  var tmp_266: int;
  var tmp_267: int;
  var tmp_268: int;
  var tmp_269: int;
  var tmp_270: int;
  var tmp_271: int;
  var tmp_272: int;
  var tmp_273: int;
  var tmp_274: int;
  var tmp_275: int;
  var tmp_276: int;
  var tmp_277: int;
  var tmp_278: int;
  var tmp_279: int;
  result_value := 0;
  result_error := 0;
  if ((arg_0 == 0)) {
    tmp_0 := 0;
    tmp_1 := 0;
    tmp_2 := 0;
    if ((arg_2 == 1)) {
      result_value := tmp_1;
      return;
    } else {
    }
    tmp_3 := (128 * tmp_0);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + tmp_2);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  if ((arg_0 == 1)) {
    tmp_5 := 0;
    tmp_6 := 0;
    tmp_7 := 0;
    tmp_8 := (tmp_6 + 1);
    if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_9 := tmp_8;
    tmp_10 := (tmp_7 + arg_1);
    if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_11 := tmp_10;
    tmp_12 := (tmp_5 + 1);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_13 := tmp_12;
    if ((arg_2 == 1)) {
      result_value := tmp_9;
      return;
    } else {
    }
    tmp_14 := (128 * tmp_13);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_15 := (tmp_14 + tmp_11);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_15;
    return;
  } else {
  }
  if ((arg_0 == 2)) {
    tmp_16 := 0;
    tmp_17 := 0;
    tmp_18 := 0;
    tmp_19 := (tmp_17 + 1);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_20 := tmp_19;
    tmp_21 := (tmp_18 + arg_1);
    if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_22 := tmp_21;
    tmp_23 := (tmp_20 + 1);
    if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_24 := tmp_23;
    tmp_25 := (tmp_22 + arg_1);
    if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_26 := tmp_25;
    tmp_27 := (tmp_16 + 1);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_28 := tmp_27;
    tmp_29 := (tmp_24 + 1);
    if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_30 := tmp_29;
    tmp_31 := (tmp_26 + arg_1);
    if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_32 := tmp_31;
    tmp_33 := (tmp_30 + 1);
    if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_34 := tmp_33;
    tmp_35 := (tmp_32 + arg_1);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_36 := tmp_35;
    tmp_37 := (tmp_28 + 1);
    if (!(-9223372036854775808 <= tmp_37 && tmp_37 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_38 := tmp_37;
    if ((arg_2 == 1)) {
      result_value := tmp_34;
      return;
    } else {
    }
    tmp_39 := (128 * tmp_38);
    if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_40 := (tmp_39 + tmp_36);
    if (!(-9223372036854775808 <= tmp_40 && tmp_40 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_40;
    return;
  } else {
  }
  if ((arg_0 == 3)) {
    tmp_41 := 0;
    tmp_42 := 0;
    tmp_43 := 0;
    tmp_44 := (tmp_42 + 1);
    if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_45 := tmp_44;
    tmp_46 := (tmp_43 + arg_1);
    if (!(-9223372036854775808 <= tmp_46 && tmp_46 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_47 := tmp_46;
    tmp_48 := (tmp_45 + 1);
    if (!(-9223372036854775808 <= tmp_48 && tmp_48 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_49 := tmp_48;
    tmp_50 := (tmp_47 + arg_1);
    if (!(-9223372036854775808 <= tmp_50 && tmp_50 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_51 := tmp_50;
    tmp_52 := (tmp_49 + 1);
    if (!(-9223372036854775808 <= tmp_52 && tmp_52 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_53 := tmp_52;
    tmp_54 := (tmp_51 + arg_1);
    if (!(-9223372036854775808 <= tmp_54 && tmp_54 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_55 := tmp_54;
    tmp_56 := (tmp_41 + 1);
    if (!(-9223372036854775808 <= tmp_56 && tmp_56 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_57 := tmp_56;
    tmp_58 := (tmp_53 + 1);
    if (!(-9223372036854775808 <= tmp_58 && tmp_58 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_59 := tmp_58;
    tmp_60 := (tmp_55 + arg_1);
    if (!(-9223372036854775808 <= tmp_60 && tmp_60 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_61 := tmp_60;
    tmp_62 := (tmp_59 + 1);
    if (!(-9223372036854775808 <= tmp_62 && tmp_62 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_63 := tmp_62;
    tmp_64 := (tmp_61 + arg_1);
    if (!(-9223372036854775808 <= tmp_64 && tmp_64 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_65 := tmp_64;
    tmp_66 := (tmp_63 + 1);
    if (!(-9223372036854775808 <= tmp_66 && tmp_66 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_67 := tmp_66;
    tmp_68 := (tmp_65 + arg_1);
    if (!(-9223372036854775808 <= tmp_68 && tmp_68 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_69 := tmp_68;
    tmp_70 := (tmp_57 + 1);
    if (!(-9223372036854775808 <= tmp_70 && tmp_70 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_71 := tmp_70;
    tmp_72 := (tmp_67 + 1);
    if (!(-9223372036854775808 <= tmp_72 && tmp_72 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_73 := tmp_72;
    tmp_74 := (tmp_69 + arg_1);
    if (!(-9223372036854775808 <= tmp_74 && tmp_74 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_75 := tmp_74;
    tmp_76 := (tmp_73 + 1);
    if (!(-9223372036854775808 <= tmp_76 && tmp_76 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_77 := tmp_76;
    tmp_78 := (tmp_75 + arg_1);
    if (!(-9223372036854775808 <= tmp_78 && tmp_78 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_79 := tmp_78;
    tmp_80 := (tmp_77 + 1);
    if (!(-9223372036854775808 <= tmp_80 && tmp_80 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_81 := tmp_80;
    tmp_82 := (tmp_79 + arg_1);
    if (!(-9223372036854775808 <= tmp_82 && tmp_82 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_83 := tmp_82;
    tmp_84 := (tmp_71 + 1);
    if (!(-9223372036854775808 <= tmp_84 && tmp_84 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_85 := tmp_84;
    if ((arg_2 == 1)) {
      result_value := tmp_81;
      return;
    } else {
    }
    tmp_86 := (128 * tmp_85);
    if (!(-9223372036854775808 <= tmp_86 && tmp_86 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_87 := (tmp_86 + tmp_83);
    if (!(-9223372036854775808 <= tmp_87 && tmp_87 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_87;
    return;
  } else {
  }
  if ((arg_0 == 4)) {
    tmp_88 := 0;
    tmp_89 := 0;
    tmp_90 := 0;
    tmp_91 := (tmp_89 + 1);
    if (!(-9223372036854775808 <= tmp_91 && tmp_91 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_92 := tmp_91;
    tmp_93 := (tmp_90 + arg_1);
    if (!(-9223372036854775808 <= tmp_93 && tmp_93 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_94 := tmp_93;
    tmp_95 := (tmp_92 + 1);
    if (!(-9223372036854775808 <= tmp_95 && tmp_95 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_96 := tmp_95;
    tmp_97 := (tmp_94 + arg_1);
    if (!(-9223372036854775808 <= tmp_97 && tmp_97 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_98 := tmp_97;
    tmp_99 := (tmp_96 + 1);
    if (!(-9223372036854775808 <= tmp_99 && tmp_99 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_100 := tmp_99;
    tmp_101 := (tmp_98 + arg_1);
    if (!(-9223372036854775808 <= tmp_101 && tmp_101 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_102 := tmp_101;
    tmp_103 := (tmp_100 + 1);
    if (!(-9223372036854775808 <= tmp_103 && tmp_103 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_104 := tmp_103;
    tmp_105 := (tmp_102 + arg_1);
    if (!(-9223372036854775808 <= tmp_105 && tmp_105 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_106 := tmp_105;
    tmp_107 := (tmp_88 + 1);
    if (!(-9223372036854775808 <= tmp_107 && tmp_107 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_108 := tmp_107;
    tmp_109 := (tmp_104 + 1);
    if (!(-9223372036854775808 <= tmp_109 && tmp_109 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_110 := tmp_109;
    tmp_111 := (tmp_106 + arg_1);
    if (!(-9223372036854775808 <= tmp_111 && tmp_111 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_112 := tmp_111;
    tmp_113 := (tmp_110 + 1);
    if (!(-9223372036854775808 <= tmp_113 && tmp_113 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_114 := tmp_113;
    tmp_115 := (tmp_112 + arg_1);
    if (!(-9223372036854775808 <= tmp_115 && tmp_115 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_116 := tmp_115;
    tmp_117 := (tmp_114 + 1);
    if (!(-9223372036854775808 <= tmp_117 && tmp_117 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_118 := tmp_117;
    tmp_119 := (tmp_116 + arg_1);
    if (!(-9223372036854775808 <= tmp_119 && tmp_119 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_120 := tmp_119;
    tmp_121 := (tmp_118 + 1);
    if (!(-9223372036854775808 <= tmp_121 && tmp_121 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_122 := tmp_121;
    tmp_123 := (tmp_120 + arg_1);
    if (!(-9223372036854775808 <= tmp_123 && tmp_123 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_124 := tmp_123;
    tmp_125 := (tmp_108 + 1);
    if (!(-9223372036854775808 <= tmp_125 && tmp_125 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_126 := tmp_125;
    tmp_127 := (tmp_122 + 1);
    if (!(-9223372036854775808 <= tmp_127 && tmp_127 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_128 := tmp_127;
    tmp_129 := (tmp_124 + arg_1);
    if (!(-9223372036854775808 <= tmp_129 && tmp_129 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_130 := tmp_129;
    tmp_131 := (tmp_128 + 1);
    if (!(-9223372036854775808 <= tmp_131 && tmp_131 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_132 := tmp_131;
    tmp_133 := (tmp_130 + arg_1);
    if (!(-9223372036854775808 <= tmp_133 && tmp_133 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_134 := tmp_133;
    tmp_135 := (tmp_132 + 1);
    if (!(-9223372036854775808 <= tmp_135 && tmp_135 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_136 := tmp_135;
    tmp_137 := (tmp_134 + arg_1);
    if (!(-9223372036854775808 <= tmp_137 && tmp_137 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_138 := tmp_137;
    tmp_139 := (tmp_136 + 1);
    if (!(-9223372036854775808 <= tmp_139 && tmp_139 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_140 := tmp_139;
    tmp_141 := (tmp_138 + arg_1);
    if (!(-9223372036854775808 <= tmp_141 && tmp_141 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_142 := tmp_141;
    tmp_143 := (tmp_126 + 1);
    if (!(-9223372036854775808 <= tmp_143 && tmp_143 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_144 := tmp_143;
    tmp_145 := (tmp_140 + 1);
    if (!(-9223372036854775808 <= tmp_145 && tmp_145 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_146 := tmp_145;
    tmp_147 := (tmp_142 + arg_1);
    if (!(-9223372036854775808 <= tmp_147 && tmp_147 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_148 := tmp_147;
    tmp_149 := (tmp_146 + 1);
    if (!(-9223372036854775808 <= tmp_149 && tmp_149 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_150 := tmp_149;
    tmp_151 := (tmp_148 + arg_1);
    if (!(-9223372036854775808 <= tmp_151 && tmp_151 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_152 := tmp_151;
    tmp_153 := (tmp_150 + 1);
    if (!(-9223372036854775808 <= tmp_153 && tmp_153 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_154 := tmp_153;
    tmp_155 := (tmp_152 + arg_1);
    if (!(-9223372036854775808 <= tmp_155 && tmp_155 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_156 := tmp_155;
    tmp_157 := (tmp_154 + 1);
    if (!(-9223372036854775808 <= tmp_157 && tmp_157 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_158 := tmp_157;
    tmp_159 := (tmp_156 + arg_1);
    if (!(-9223372036854775808 <= tmp_159 && tmp_159 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_160 := tmp_159;
    tmp_161 := (tmp_144 + 1);
    if (!(-9223372036854775808 <= tmp_161 && tmp_161 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_162 := tmp_161;
    if ((arg_2 == 1)) {
      result_value := tmp_158;
      return;
    } else {
    }
    tmp_163 := (128 * tmp_162);
    if (!(-9223372036854775808 <= tmp_163 && tmp_163 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_164 := (tmp_163 + tmp_160);
    if (!(-9223372036854775808 <= tmp_164 && tmp_164 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_164;
    return;
  } else {
  }
  tmp_165 := 0;
  tmp_166 := 0;
  tmp_167 := 0;
  tmp_168 := (tmp_166 + 1);
  if (!(-9223372036854775808 <= tmp_168 && tmp_168 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_169 := tmp_168;
  tmp_170 := (tmp_167 + arg_1);
  if (!(-9223372036854775808 <= tmp_170 && tmp_170 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_171 := tmp_170;
  tmp_172 := (tmp_169 + 1);
  if (!(-9223372036854775808 <= tmp_172 && tmp_172 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_173 := tmp_172;
  tmp_174 := (tmp_171 + arg_1);
  if (!(-9223372036854775808 <= tmp_174 && tmp_174 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_175 := tmp_174;
  tmp_176 := (tmp_173 + 1);
  if (!(-9223372036854775808 <= tmp_176 && tmp_176 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_177 := tmp_176;
  tmp_178 := (tmp_175 + arg_1);
  if (!(-9223372036854775808 <= tmp_178 && tmp_178 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_179 := tmp_178;
  tmp_180 := (tmp_177 + 1);
  if (!(-9223372036854775808 <= tmp_180 && tmp_180 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_181 := tmp_180;
  tmp_182 := (tmp_179 + arg_1);
  if (!(-9223372036854775808 <= tmp_182 && tmp_182 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_183 := tmp_182;
  tmp_184 := (tmp_181 + 1);
  if (!(-9223372036854775808 <= tmp_184 && tmp_184 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_185 := tmp_184;
  tmp_186 := (tmp_183 + arg_1);
  if (!(-9223372036854775808 <= tmp_186 && tmp_186 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_187 := tmp_186;
  tmp_188 := (tmp_165 + 1);
  if (!(-9223372036854775808 <= tmp_188 && tmp_188 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_189 := tmp_188;
  tmp_190 := (tmp_185 + 1);
  if (!(-9223372036854775808 <= tmp_190 && tmp_190 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_191 := tmp_190;
  tmp_192 := (tmp_187 + arg_1);
  if (!(-9223372036854775808 <= tmp_192 && tmp_192 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_193 := tmp_192;
  tmp_194 := (tmp_191 + 1);
  if (!(-9223372036854775808 <= tmp_194 && tmp_194 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_195 := tmp_194;
  tmp_196 := (tmp_193 + arg_1);
  if (!(-9223372036854775808 <= tmp_196 && tmp_196 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_197 := tmp_196;
  tmp_198 := (tmp_195 + 1);
  if (!(-9223372036854775808 <= tmp_198 && tmp_198 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_199 := tmp_198;
  tmp_200 := (tmp_197 + arg_1);
  if (!(-9223372036854775808 <= tmp_200 && tmp_200 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_201 := tmp_200;
  tmp_202 := (tmp_199 + 1);
  if (!(-9223372036854775808 <= tmp_202 && tmp_202 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_203 := tmp_202;
  tmp_204 := (tmp_201 + arg_1);
  if (!(-9223372036854775808 <= tmp_204 && tmp_204 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_205 := tmp_204;
  tmp_206 := (tmp_203 + 1);
  if (!(-9223372036854775808 <= tmp_206 && tmp_206 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_207 := tmp_206;
  tmp_208 := (tmp_205 + arg_1);
  if (!(-9223372036854775808 <= tmp_208 && tmp_208 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_209 := tmp_208;
  tmp_210 := (tmp_189 + 1);
  if (!(-9223372036854775808 <= tmp_210 && tmp_210 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_211 := tmp_210;
  tmp_212 := (tmp_207 + 1);
  if (!(-9223372036854775808 <= tmp_212 && tmp_212 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_213 := tmp_212;
  tmp_214 := (tmp_209 + arg_1);
  if (!(-9223372036854775808 <= tmp_214 && tmp_214 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_215 := tmp_214;
  tmp_216 := (tmp_213 + 1);
  if (!(-9223372036854775808 <= tmp_216 && tmp_216 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_217 := tmp_216;
  tmp_218 := (tmp_215 + arg_1);
  if (!(-9223372036854775808 <= tmp_218 && tmp_218 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_219 := tmp_218;
  tmp_220 := (tmp_217 + 1);
  if (!(-9223372036854775808 <= tmp_220 && tmp_220 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_221 := tmp_220;
  tmp_222 := (tmp_219 + arg_1);
  if (!(-9223372036854775808 <= tmp_222 && tmp_222 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_223 := tmp_222;
  tmp_224 := (tmp_221 + 1);
  if (!(-9223372036854775808 <= tmp_224 && tmp_224 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_225 := tmp_224;
  tmp_226 := (tmp_223 + arg_1);
  if (!(-9223372036854775808 <= tmp_226 && tmp_226 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_227 := tmp_226;
  tmp_228 := (tmp_225 + 1);
  if (!(-9223372036854775808 <= tmp_228 && tmp_228 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_229 := tmp_228;
  tmp_230 := (tmp_227 + arg_1);
  if (!(-9223372036854775808 <= tmp_230 && tmp_230 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_231 := tmp_230;
  tmp_232 := (tmp_211 + 1);
  if (!(-9223372036854775808 <= tmp_232 && tmp_232 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_233 := tmp_232;
  tmp_234 := (tmp_229 + 1);
  if (!(-9223372036854775808 <= tmp_234 && tmp_234 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_235 := tmp_234;
  tmp_236 := (tmp_231 + arg_1);
  if (!(-9223372036854775808 <= tmp_236 && tmp_236 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_237 := tmp_236;
  tmp_238 := (tmp_235 + 1);
  if (!(-9223372036854775808 <= tmp_238 && tmp_238 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_239 := tmp_238;
  tmp_240 := (tmp_237 + arg_1);
  if (!(-9223372036854775808 <= tmp_240 && tmp_240 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_241 := tmp_240;
  tmp_242 := (tmp_239 + 1);
  if (!(-9223372036854775808 <= tmp_242 && tmp_242 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_243 := tmp_242;
  tmp_244 := (tmp_241 + arg_1);
  if (!(-9223372036854775808 <= tmp_244 && tmp_244 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_245 := tmp_244;
  tmp_246 := (tmp_243 + 1);
  if (!(-9223372036854775808 <= tmp_246 && tmp_246 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_247 := tmp_246;
  tmp_248 := (tmp_245 + arg_1);
  if (!(-9223372036854775808 <= tmp_248 && tmp_248 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_249 := tmp_248;
  tmp_250 := (tmp_247 + 1);
  if (!(-9223372036854775808 <= tmp_250 && tmp_250 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_251 := tmp_250;
  tmp_252 := (tmp_249 + arg_1);
  if (!(-9223372036854775808 <= tmp_252 && tmp_252 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_253 := tmp_252;
  tmp_254 := (tmp_233 + 1);
  if (!(-9223372036854775808 <= tmp_254 && tmp_254 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_255 := tmp_254;
  tmp_256 := (tmp_251 + 1);
  if (!(-9223372036854775808 <= tmp_256 && tmp_256 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_257 := tmp_256;
  tmp_258 := (tmp_253 + arg_1);
  if (!(-9223372036854775808 <= tmp_258 && tmp_258 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_259 := tmp_258;
  tmp_260 := (tmp_257 + 1);
  if (!(-9223372036854775808 <= tmp_260 && tmp_260 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_261 := tmp_260;
  tmp_262 := (tmp_259 + arg_1);
  if (!(-9223372036854775808 <= tmp_262 && tmp_262 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_263 := tmp_262;
  tmp_264 := (tmp_261 + 1);
  if (!(-9223372036854775808 <= tmp_264 && tmp_264 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_265 := tmp_264;
  tmp_266 := (tmp_263 + arg_1);
  if (!(-9223372036854775808 <= tmp_266 && tmp_266 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_267 := tmp_266;
  tmp_268 := (tmp_265 + 1);
  if (!(-9223372036854775808 <= tmp_268 && tmp_268 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_269 := tmp_268;
  tmp_270 := (tmp_267 + arg_1);
  if (!(-9223372036854775808 <= tmp_270 && tmp_270 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_271 := tmp_270;
  tmp_272 := (tmp_269 + 1);
  if (!(-9223372036854775808 <= tmp_272 && tmp_272 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_273 := tmp_272;
  tmp_274 := (tmp_271 + arg_1);
  if (!(-9223372036854775808 <= tmp_274 && tmp_274 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_275 := tmp_274;
  tmp_276 := (tmp_255 + 1);
  if (!(-9223372036854775808 <= tmp_276 && tmp_276 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_277 := tmp_276;
  if ((arg_2 == 1)) {
    result_value := tmp_273;
    return;
  } else {
  }
  tmp_278 := (128 * tmp_277);
  if (!(-9223372036854775808 <= tmp_278 && tmp_278 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_279 := (tmp_278 + tmp_275);
  if (!(-9223372036854775808 <= tmp_279 && tmp_279 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_279;
  return;
  assert false;
}

procedure required_body_function_6b8adc80ddcad87733abf3880241d27364317b41aa33711a4be8b288d57939ad(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))))));

procedure refinement_function_6b8adc80ddcad87733abf3880241d27364317b41aa33711a4be8b288d57939ad(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))))));
}

procedure body_function_9376063dad0ad871166777c2ff9c884d959e18dbb7e7edc0c878b345e646ca39(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  var tmp_8: int;
  var tmp_9: int;
  var tmp_10: int;
  var tmp_11: int;
  var tmp_12: int;
  var tmp_13: int;
  var tmp_14: int;
  var tmp_15: int;
  var tmp_16: int;
  var tmp_17: int;
  var tmp_18: int;
  var tmp_19: int;
  var tmp_20: int;
  var tmp_21: int;
  var tmp_22: int;
  var tmp_23: int;
  var tmp_24: int;
  var tmp_25: int;
  var tmp_26: int;
  var tmp_27: int;
  var tmp_28: int;
  var tmp_29: int;
  var tmp_30: int;
  var tmp_31: int;
  var tmp_32: int;
  var tmp_33: int;
  var tmp_34: int;
  var tmp_35: int;
  var tmp_36: int;
  var tmp_37: int;
  var tmp_38: int;
  var tmp_39: int;
  var tmp_40: int;
  var tmp_41: int;
  var tmp_42: int;
  var tmp_43: int;
  var tmp_44: int;
  var tmp_45: int;
  var tmp_46: int;
  var tmp_47: int;
  var tmp_48: int;
  var tmp_49: int;
  var tmp_50: int;
  var tmp_51: int;
  var tmp_52: int;
  var tmp_53: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := 0;
  tmp_1 := 0;
  tmp_2 := 0;
  tmp_3 := arg_0;
  if ((tmp_3 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_1;
      return;
    } else {
    }
    tmp_4 := (128 * tmp_0);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_5 := (tmp_4 + tmp_2);
    if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_5;
    return;
  } else {
  }
  tmp_6 := (tmp_1 + 1);
  if (!(-9223372036854775808 <= tmp_6 && tmp_6 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_7 := tmp_6;
  tmp_8 := (tmp_2 + arg_1);
  if (!(-9223372036854775808 <= tmp_8 && tmp_8 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_9 := tmp_8;
  tmp_10 := (tmp_0 + 1);
  if (!(-9223372036854775808 <= tmp_10 && tmp_10 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_11 := tmp_10;
  tmp_12 := (tmp_3 - 1);
  if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_13 := tmp_12;
  if ((tmp_13 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_7;
      return;
    } else {
    }
    tmp_14 := (128 * tmp_11);
    if (!(-9223372036854775808 <= tmp_14 && tmp_14 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_15 := (tmp_14 + tmp_9);
    if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_15;
    return;
  } else {
  }
  tmp_16 := (tmp_7 + 1);
  if (!(-9223372036854775808 <= tmp_16 && tmp_16 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_17 := tmp_16;
  tmp_18 := (tmp_9 + arg_1);
  if (!(-9223372036854775808 <= tmp_18 && tmp_18 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_19 := tmp_18;
  tmp_20 := (tmp_11 + 1);
  if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_21 := tmp_20;
  tmp_22 := (tmp_13 - 1);
  if (!(-9223372036854775808 <= tmp_22 && tmp_22 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_23 := tmp_22;
  if ((tmp_23 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_17;
      return;
    } else {
    }
    tmp_24 := (128 * tmp_21);
    if (!(-9223372036854775808 <= tmp_24 && tmp_24 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_25 := (tmp_24 + tmp_19);
    if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_25;
    return;
  } else {
  }
  tmp_26 := (tmp_17 + 1);
  if (!(-9223372036854775808 <= tmp_26 && tmp_26 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_27 := tmp_26;
  tmp_28 := (tmp_19 + arg_1);
  if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_29 := tmp_28;
  tmp_30 := (tmp_21 + 1);
  if (!(-9223372036854775808 <= tmp_30 && tmp_30 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_31 := tmp_30;
  tmp_32 := (tmp_23 - 1);
  if (!(-9223372036854775808 <= tmp_32 && tmp_32 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_33 := tmp_32;
  if ((tmp_33 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_27;
      return;
    } else {
    }
    tmp_34 := (128 * tmp_31);
    if (!(-9223372036854775808 <= tmp_34 && tmp_34 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_35 := (tmp_34 + tmp_29);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_35;
    return;
  } else {
  }
  tmp_36 := (tmp_27 + 1);
  if (!(-9223372036854775808 <= tmp_36 && tmp_36 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_37 := tmp_36;
  tmp_38 := (tmp_29 + arg_1);
  if (!(-9223372036854775808 <= tmp_38 && tmp_38 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_39 := tmp_38;
  tmp_40 := (tmp_31 + 1);
  if (!(-9223372036854775808 <= tmp_40 && tmp_40 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_41 := tmp_40;
  tmp_42 := (tmp_33 - 1);
  if (!(-9223372036854775808 <= tmp_42 && tmp_42 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_43 := tmp_42;
  if ((tmp_43 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_37;
      return;
    } else {
    }
    tmp_44 := (128 * tmp_41);
    if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_45 := (tmp_44 + tmp_39);
    if (!(-9223372036854775808 <= tmp_45 && tmp_45 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_45;
    return;
  } else {
  }
  tmp_46 := (tmp_37 + 1);
  if (!(-9223372036854775808 <= tmp_46 && tmp_46 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_47 := tmp_46;
  tmp_48 := (tmp_39 + arg_1);
  if (!(-9223372036854775808 <= tmp_48 && tmp_48 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_49 := tmp_48;
  tmp_50 := (tmp_41 + 1);
  if (!(-9223372036854775808 <= tmp_50 && tmp_50 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_51 := tmp_50;
  if ((arg_2 == 1)) {
    result_value := tmp_47;
    return;
  } else {
  }
  tmp_52 := (128 * tmp_51);
  if (!(-9223372036854775808 <= tmp_52 && tmp_52 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_53 := (tmp_52 + tmp_49);
  if (!(-9223372036854775808 <= tmp_53 && tmp_53 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_53;
  return;
  assert false;
}

procedure required_body_function_9376063dad0ad871166777c2ff9c884d959e18dbb7e7edc0c878b345e646ca39(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));

procedure refinement_function_9376063dad0ad871166777c2ff9c884d959e18dbb7e7edc0c878b345e646ca39(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
}

procedure body_function_9860dc3d000100d307a7ae5823659cb97ef9c5ce24e5df963d5b536a3c441ca5(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value <= (130 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  var tmp_8: int;
  var tmp_9: int;
  var tmp_10: int;
  var tmp_11: int;
  var tmp_12: int;
  var tmp_13: int;
  var tmp_14: int;
  var tmp_15: int;
  var tmp_16: int;
  var tmp_17: int;
  var tmp_18: int;
  var tmp_19: int;
  var tmp_20: int;
  var tmp_21: int;
  var tmp_22: int;
  var tmp_23: int;
  var tmp_24: int;
  var tmp_25: int;
  var tmp_26: int;
  var tmp_27: int;
  var tmp_28: int;
  var tmp_29: int;
  var tmp_30: int;
  var tmp_31: int;
  var tmp_32: int;
  var tmp_33: int;
  var tmp_34: int;
  var tmp_35: int;
  var tmp_36: int;
  var tmp_37: int;
  var tmp_38: int;
  var tmp_39: int;
  var tmp_40: int;
  var tmp_41: int;
  var tmp_42: int;
  var tmp_43: int;
  var tmp_44: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := 0;
  tmp_1 := 0;
  tmp_2 := 0;
  if ((arg_0 <= 1)) {
    if ((arg_2 == 1)) {
      result_value := tmp_1;
      return;
    } else {
    }
    tmp_3 := (128 * tmp_0);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + tmp_2);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (tmp_1 + 1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  tmp_7 := (tmp_2 + arg_1);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_8 := tmp_7;
  tmp_9 := (tmp_0 + 1);
  if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_10 := tmp_9;
  if ((arg_0 <= 2)) {
    if ((arg_2 == 1)) {
      result_value := tmp_6;
      return;
    } else {
    }
    tmp_11 := (128 * tmp_10);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_12 := (tmp_11 + tmp_8);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_12;
    return;
  } else {
  }
  tmp_13 := (tmp_6 + 1);
  if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_14 := tmp_13;
  tmp_15 := (tmp_8 + arg_1);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := tmp_15;
  tmp_17 := (tmp_10 + 1);
  if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_18 := tmp_17;
  if ((arg_0 <= 3)) {
    if ((arg_2 == 1)) {
      result_value := tmp_14;
      return;
    } else {
    }
    tmp_19 := (128 * tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_20 := (tmp_19 + tmp_16);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_20;
    return;
  } else {
  }
  tmp_21 := (tmp_14 + 1);
  if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_22 := tmp_21;
  tmp_23 := (tmp_16 + arg_1);
  if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_24 := tmp_23;
  tmp_25 := (tmp_18 + 1);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := tmp_25;
  if ((arg_0 <= 4)) {
    if ((arg_2 == 1)) {
      result_value := tmp_22;
      return;
    } else {
    }
    tmp_27 := (128 * tmp_26);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_28 := (tmp_27 + tmp_24);
    if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_28;
    return;
  } else {
  }
  tmp_29 := (tmp_22 + 1);
  if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_30 := tmp_29;
  tmp_31 := (tmp_24 + arg_1);
  if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_32 := tmp_31;
  tmp_33 := (tmp_26 + 1);
  if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_34 := tmp_33;
  if ((arg_0 <= 5)) {
    if ((arg_2 == 1)) {
      result_value := tmp_30;
      return;
    } else {
    }
    tmp_35 := (128 * tmp_34);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_36 := (tmp_35 + tmp_32);
    if (!(-9223372036854775808 <= tmp_36 && tmp_36 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_36;
    return;
  } else {
  }
  tmp_37 := (tmp_30 + 1);
  if (!(-9223372036854775808 <= tmp_37 && tmp_37 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_38 := tmp_37;
  tmp_39 := (tmp_32 + arg_1);
  if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_40 := tmp_39;
  tmp_41 := (tmp_34 + 1);
  if (!(-9223372036854775808 <= tmp_41 && tmp_41 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_42 := tmp_41;
  if ((arg_2 == 1)) {
    result_value := tmp_38;
    return;
  } else {
  }
  tmp_43 := (128 * tmp_42);
  if (!(-9223372036854775808 <= tmp_43 && tmp_43 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_44 := (tmp_43 + tmp_40);
  if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_44;
  return;
  assert false;
}

procedure required_body_function_9860dc3d000100d307a7ae5823659cb97ef9c5ce24e5df963d5b536a3c441ca5(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((result_value <= (130 * arg_0)))));

procedure refinement_function_9860dc3d000100d307a7ae5823659cb97ef9c5ce24e5df963d5b536a3c441ca5(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((result_value <= (130 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((result_value <= (130 * arg_0)))));
}

procedure body_function_fa619d77d85000b1b3627dd6ea8d150f2dbb786ccf37af3cbbce4713ff8f30ba(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
{
  var tmp_0: int;
  var tmp_1: int;
  var tmp_2: int;
  var tmp_3: int;
  var tmp_4: int;
  var tmp_5: int;
  var tmp_6: int;
  var tmp_7: int;
  var tmp_8: int;
  var tmp_9: int;
  var tmp_10: int;
  var tmp_11: int;
  var tmp_12: int;
  var tmp_13: int;
  var tmp_14: int;
  var tmp_15: int;
  var tmp_16: int;
  var tmp_17: int;
  var tmp_18: int;
  var tmp_19: int;
  var tmp_20: int;
  var tmp_21: int;
  var tmp_22: int;
  var tmp_23: int;
  var tmp_24: int;
  var tmp_25: int;
  var tmp_26: int;
  var tmp_27: int;
  var tmp_28: int;
  var tmp_29: int;
  var tmp_30: int;
  var tmp_31: int;
  var tmp_32: int;
  var tmp_33: int;
  var tmp_34: int;
  var tmp_35: int;
  var tmp_36: int;
  var tmp_37: int;
  var tmp_38: int;
  var tmp_39: int;
  var tmp_40: int;
  var tmp_41: int;
  var tmp_42: int;
  var tmp_43: int;
  var tmp_44: int;
  result_value := 0;
  result_error := 0;
  tmp_0 := 0;
  tmp_1 := 0;
  tmp_2 := 0;
  if ((arg_0 <= 0)) {
    if ((arg_2 == 1)) {
      result_value := tmp_1;
      return;
    } else {
    }
    tmp_3 := (128 * tmp_0);
    if (!(-9223372036854775808 <= tmp_3 && tmp_3 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_4 := (tmp_3 + tmp_2);
    if (!(-9223372036854775808 <= tmp_4 && tmp_4 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_4;
    return;
  } else {
  }
  tmp_5 := (tmp_1 + 1);
  if (!(-9223372036854775808 <= tmp_5 && tmp_5 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_6 := tmp_5;
  tmp_7 := (tmp_2 + arg_1);
  if (!(-9223372036854775808 <= tmp_7 && tmp_7 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_8 := tmp_7;
  tmp_9 := (tmp_0 + 1);
  if (!(-9223372036854775808 <= tmp_9 && tmp_9 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_10 := tmp_9;
  if ((arg_0 <= 1)) {
    if ((arg_2 == 1)) {
      result_value := tmp_6;
      return;
    } else {
    }
    tmp_11 := (128 * tmp_10);
    if (!(-9223372036854775808 <= tmp_11 && tmp_11 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_12 := (tmp_11 + tmp_8);
    if (!(-9223372036854775808 <= tmp_12 && tmp_12 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_12;
    return;
  } else {
  }
  tmp_13 := (tmp_6 + 1);
  if (!(-9223372036854775808 <= tmp_13 && tmp_13 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_14 := tmp_13;
  tmp_15 := (tmp_8 + arg_1);
  if (!(-9223372036854775808 <= tmp_15 && tmp_15 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_16 := tmp_15;
  tmp_17 := (tmp_10 + 1);
  if (!(-9223372036854775808 <= tmp_17 && tmp_17 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_18 := tmp_17;
  if ((arg_0 <= 2)) {
    if ((arg_2 == 1)) {
      result_value := tmp_14;
      return;
    } else {
    }
    tmp_19 := (128 * tmp_18);
    if (!(-9223372036854775808 <= tmp_19 && tmp_19 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_20 := (tmp_19 + tmp_16);
    if (!(-9223372036854775808 <= tmp_20 && tmp_20 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_20;
    return;
  } else {
  }
  tmp_21 := (tmp_14 + 1);
  if (!(-9223372036854775808 <= tmp_21 && tmp_21 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_22 := tmp_21;
  tmp_23 := (tmp_16 + arg_1);
  if (!(-9223372036854775808 <= tmp_23 && tmp_23 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_24 := tmp_23;
  tmp_25 := (tmp_18 + 1);
  if (!(-9223372036854775808 <= tmp_25 && tmp_25 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_26 := tmp_25;
  if ((arg_0 <= 3)) {
    if ((arg_2 == 1)) {
      result_value := tmp_22;
      return;
    } else {
    }
    tmp_27 := (128 * tmp_26);
    if (!(-9223372036854775808 <= tmp_27 && tmp_27 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_28 := (tmp_27 + tmp_24);
    if (!(-9223372036854775808 <= tmp_28 && tmp_28 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_28;
    return;
  } else {
  }
  tmp_29 := (tmp_22 + 1);
  if (!(-9223372036854775808 <= tmp_29 && tmp_29 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_30 := tmp_29;
  tmp_31 := (tmp_24 + arg_1);
  if (!(-9223372036854775808 <= tmp_31 && tmp_31 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_32 := tmp_31;
  tmp_33 := (tmp_26 + 1);
  if (!(-9223372036854775808 <= tmp_33 && tmp_33 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_34 := tmp_33;
  if ((arg_0 <= 4)) {
    if ((arg_2 == 1)) {
      result_value := tmp_30;
      return;
    } else {
    }
    tmp_35 := (128 * tmp_34);
    if (!(-9223372036854775808 <= tmp_35 && tmp_35 <= 9223372036854775807)) { result_error := 1; return; }
    tmp_36 := (tmp_35 + tmp_32);
    if (!(-9223372036854775808 <= tmp_36 && tmp_36 <= 9223372036854775807)) { result_error := 1; return; }
    result_value := tmp_36;
    return;
  } else {
  }
  tmp_37 := (tmp_30 + 1);
  if (!(-9223372036854775808 <= tmp_37 && tmp_37 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_38 := tmp_37;
  tmp_39 := (tmp_32 + arg_1);
  if (!(-9223372036854775808 <= tmp_39 && tmp_39 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_40 := tmp_39;
  tmp_41 := (tmp_34 + 1);
  if (!(-9223372036854775808 <= tmp_41 && tmp_41 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_42 := tmp_41;
  if ((arg_2 == 1)) {
    result_value := tmp_38;
    return;
  } else {
  }
  tmp_43 := (128 * tmp_42);
  if (!(-9223372036854775808 <= tmp_43 && tmp_43 <= 9223372036854775807)) { result_error := 1; return; }
  tmp_44 := (tmp_43 + tmp_40);
  if (!(-9223372036854775808 <= tmp_44 && tmp_44 <= 9223372036854775807)) { result_error := 1; return; }
  result_value := tmp_44;
  return;
  assert false;
}

procedure required_body_function_fa619d77d85000b1b3627dd6ea8d150f2dbb786ccf37af3cbbce4713ff8f30ba(arg_0: int, arg_1: int, arg_2: int) returns (result_value: int, result_error: int);
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  ensures (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  ensures ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));

procedure refinement_function_fa619d77d85000b1b3627dd6ea8d150f2dbb786ccf37af3cbbce4713ff8f30ba(arg_0: int, arg_1: int, arg_2: int)
  requires ((-9223372036854775808 <= arg_0 && arg_0 <= 9223372036854775807) && (-9223372036854775808 <= arg_1 && arg_1 <= 9223372036854775807) && (-9223372036854775808 <= arg_2 && arg_2 <= 9223372036854775807));
  requires (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
{
  var result_value: int;
  var result_error: int;
  assert {:msg "provider strengthens public preconditions"} (((0 <= arg_1) && (arg_1 <= 2)) && ((0 <= arg_0) && (arg_0 <= 5)) && (arg_2 == 0));
  havoc result_value, result_error;
  assume (-9223372036854775808 <= result_value && result_value <= 9223372036854775807);
  assume ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
  assume {:captureState "refinement_outcome"} true;
  assert {:msg "provider weakens public guarantees"} ((result_error == 0 && ((((128 * arg_0) <= result_value) && (result_value < (128 * (arg_0 + 1)))) && (result_value <= (130 * arg_0)))));
}
