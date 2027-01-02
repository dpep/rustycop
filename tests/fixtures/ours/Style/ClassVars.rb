#--- {"source": "@@a = 1\n@@b ||= 2\n@@c, d = 3\n@@a += 1\na.class_variable_set(:@@b, 1)\nclass_variable_set\na&.class_variable_set(:@@b, 1)\n@@é = 1\nfor @@a in b; end\nbegin; rescue => @@a; end\n"}
