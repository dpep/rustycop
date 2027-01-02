#--- {"source": "A = 1.freeze\nB = :a.freeze\nC = 'a'.freeze\nD = \"a#{b}\".freeze\nE = (1..2).freeze\nF = /a/.freeze\nG = (1 + 2).freeze\nH = [1].freeze\nI = ('a' * 2).freeze\nJ = (a > b).freeze\nK = a.size.freeze\nL = nil.freeze\nM = 1&.freeze\nN = 1.5r.freeze\nO = a.b.freeze\nP = (a).freeze\n"}
#--- {"source": "A = 'a'.freeze\n", "ruby": "2.7"}
#--- {"source": "# frozen_string_literal: true\nA = 'a'.freeze\nB = \"a#{b}\".freeze\n", "ruby": "2.7"}
