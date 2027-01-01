#--- {"ruby": "2.7", "source": "A = [1]\nB = 'a'\nC = \"a#{b}\"\nD = /a/\nE = (1..2)\nF = 1..2\nG = a, b\nH = *a\nI = [*(1..2)]\nJ ||= {}\nK, L = [], {}\nM::N = `a`\nO = <<P\na#{1}\nP\nQ += []\nR = 'é' \"a\"\nS = __FILE__\nT = \"a#@b\"\n"}
#--- {"ruby": "3.0", "source": "A = [1]\nB = 'a'\nC = \"a#{b}\"\nD = /a/\nE = (1..2)\nF = 1..2\nG = a, b\nH = *a\nI = [*(1..2)]\nJ ||= {}\nK, L = [], {}\nM::N = `a`\nO = <<P\na#{1}\nP\nQ += []\nR = 'é' \"a\"\nS = __FILE__\nT = \"a#@b\"\n"}
#--- {"ruby": "3.4", "source": "A = [1]\nB = 'a'\nC = \"a#{b}\"\nD = /a/\nE = (1..2)\nF = 1..2\nG = a, b\nH = *a\nI = [*(1..2)]\nJ ||= {}\nK, L = [], {}\nM::N = `a`\nO = <<P\na#{1}\nP\nQ += []\nR = 'é' \"a\"\nS = __FILE__\nT = \"a#@b\"\n"}
#--- {"source": "# a\n\n# Frozen-String-Literal: TRUE\n\nA = 'a'\nB = \"a#{b}\"\nC = <<D\na\nD\nE = <<F\n#{a}\nF\n"}
#--- {"source": "# -*- frozen_string_literal: true; coding: utf-8 -*-\nA = 'a'\n"}
#--- {"source": "# frozen_string_literal: false\n# frozen_string_literal: true\nA = 'a'\n"}
#--- {"why": "Only the lines before the first code count.", "source": "a; # frozen_string_literal: true\nA = 'a'\n"}
#--- {"why": "Only the lines before the first code count.", "source": "﻿=begin\n=end\n# frozen_string_literal: true\nA = 'a'\n"}
#--- {"others": {"AllCops": {"StringLiteralsFrozenByDefault": true}}, "source": "A = 'a'\nB = []\n"}
#--- {"source": "A = []\n# shareable_constant_value: literal\nA = []\n# shareable_constant_value: none\nB = []\n'\n# shareable_constant_value: experimental_copy\n'\nC = {}\nD = [\n# shareable_constant_value: none\n]\n# shareable_constant_value: a\nE = {}\n"}
#--- {"ruby": "2.7", "source": "# shareable_constant_value: literal\nA = []\n"}
#--- {"config": {"EnforcedStyle": "strict"}, "source": "A = b\nB = b.c 1\nC = b&.c(1)\nD = b.c\nE = b[1]\nF = b ? c : d\nG = (b; c)\nH = (1)\nI = ((b))\nJ = (k = 1)\nK = L = 1\nM = ENV['a']\nN = ENV['a'] || b\nO = Struct.new(:a) { }\nP = ::Data.define\nQ = b.freeze\nR = b.freeze(1)\nS = 1 + b\nT = b * 1.0\nU = b == c\nV = b.count { it }\nW = b&.size\nX = b && c\nY = A::B\nZ = not(b)\n"}
#--- {"config": {"EnforcedStyle": "strict"}, "source": "A = self\nB = -> { }\nC = b { }\nD = b do end\nE = b += 1\nF = b.c = 1\nG = <<A.a\n\nA\nH = :a\nI = 1 << b\nJ = b << 1\nK = Struct.new { _1 }\nL = b.!= c\nM = if b then c end\nN = __LINE__\nO = b = 'é'\nQ = b 1\nR = nil\nS = A::ENV['b']\nT = 1.+(b, c)\n"}
#--- {"config": {"EnforcedStyle": "strict"}, "source": "(A ||= b)\nA &&= b\nA ||= b.c d\nfor A in b; end\nbegin\nrescue => A\nend\n"}
#--- {"config": {"Recursive": true}, "source": "A = [[1], { 'a' => %w[b], b: [c] }, *d, 'é']\nB = [[1], [2].freeze].freeze\nC = { a => [], **b }\nD = { a:, b: [[]] }.freeze\nE = [*[a]]\nF = [[*[a]], [*(1..2)]].freeze\nG = [%i[a], 1, (1..2), b].freeze\nH = { [1] => 2 }\nI = [b => c]\nJ = 'a'.freeze\nK = [].freeze(1)\n"}
#--- {"config": {"Recursive": true, "EnforcedStyle": "strict"}, "source": "A = [a, { b:, c: d(1) }].freeze\nB = { b:, c: [[]] }\nC = a\n"}
