# frozen_string_literal: true

# usage: code.rb > CODE.json
#        code.rb RUBOCOP GEM > CODE.json
#
# The code that each cop runs, in the RuboCop that is the current directory, or that each cop of a gem runs, in these
# directories: two versions of a cop with the same code do
# the same, as far as SHARED does. Each cop has a list of parts, and each part a digest of its syntax tree, without
# comments and layout.
#
# A part is a method, a constant, or what else is in a class or module, such as its includes. A cop has all parts of its
# own file. Of mixins, superclasses, correctors and helpers that its parts name, it has the parts that are named in turn,
# whoever they are called on. So this finds too much rather than too little.

require "digest"
require "json"
require "prism"

ROOTS = (ARGV.empty? ? ["."] : ARGV).map { |dir| "#{dir}/" }.freeze

def files_of(pattern) = ROOTS.to_h { |root| [root, Dir.glob(pattern, base: root).sort] }

# What every cop goes through changes with each release, so that it can't tell one cop from another. Nor can what runs
# around the cops, such as formatters. DESIGN.md D13 lists this as a risk. It may call any method of a cop that it names.
SHARED = files_of("lib/rubocop/{#{%w[
  ast_aliases cli config config_loader config_store core_ext/* formatter formatter/* lsp lsp/* options remote_config
  result_cache runner server server/* target_finder util version
  cop/autocorrect_logic cop/badge cop/base cop/commissioner cop/corrector cop/exclude_limit cop/force cop/ignored_node
  cop/lazy_loader cop/message_annotator cop/offense cop/registry cop/severity cop/team cop/util
  cop/*/base */plugin
].join(',')}}.rb").values.flatten.freeze
NAMESPACES = [%w[RuboCop], %w[RuboCop Cop]].freeze
# Called by Ruby or the commissioner, without being named.
UNNAMED = /\A(?:on_|after_|initialize|method_missing|respond_to_missing|included|extended|inherited|prepended
              |to_|each\z|call\z|hash\z|inspect\z|eql\?|coerce\z|[^a-zA-Z_])/x
DYNAMIC = %i[send public_send __send__ method instance_method define_method const_get].freeze

# rubocop-rails removes RuboCop's EnforceSuperclass and defines its own. The other file has autoloads only.
REPLACED = %w[lib/rubocop/cop/mixin.rb lib/rubocop/cop/mixin/enforce_superclass.rb].freeze

# Compared by what it returns, with the other traits of a gem's cops. Other RuboCops correct by themselves.
LEFT_OUT = "autocorrect_incompatible_with"

Part = Struct.new(:file, :owner, :name, :nodes) do
  def id = @id ||= "#{file.delete_prefix('lib/rubocop/')} #{owner.join('::')} #{name}".strip
  def digest = @digest ||= Digest::MD5.hexdigest(nodes.map { |node| shape(node) }.inspect)[0, 12]
  def names = mentioned[:names]
  def constants = mentioned[:constants]
  # Calls a method by a name that can't be read here.
  def dynamic? = mentioned[:dynamic].any?

  private

  def mentioned
    @mentioned ||= { names: {}, constants: {}, dynamic: {} }.tap do |found|
      nodes.each { |node| collect(node, found) }
    end
  end

  def collect(node, found)
    if (path = path_of(node))
      found[:constants][path] = true
      path.each { |word| found[:names][word] = true }
      return
    end
    case node
    when Prism::StringNode, Prism::SymbolNode
      # Node patterns call methods, and symbols are sent.
      node.unescaped.b.scan(/[A-Za-z_]\w*[?!=]?/n) { |word| found[:names][word] = true }
    when Prism::CallNode
      asked = node.arguments&.arguments&.first
      literal = asked.is_a?(Prism::SymbolNode) || asked.is_a?(Prism::StringNode)
      found[:dynamic][true] = true if DYNAMIC.include?(node.name) && asked && !literal
    end
    found[:names][node.name.to_s] = true if node.respond_to?(:name) && node.name
    node.compact_child_nodes.each { |child| collect(child, found) }
  end

  def shape(part)
    case part
    when Array then part.map { |each| shape(each) }
    when Prism::Node
      fields = part.deconstruct_keys(nil).except(:node_id, :location).reject { |_, value| value.is_a?(Prism::Location) }
      [part.type, part.send(:flags) & ~Prism::NodeFlags::NEWLINE, fields.map { |name, value| [name, shape(value)] }]
    else part
    end
  end
end

# `A::B` as names, or nil if it is something else or starts with an expression.
def path_of(node)
  case node
  when Prism::ConstantReadNode then [node.name.to_s]
  when Prism::ConstantPathNode
    node.parent ? path_of(node.parent)&.push(node.name.to_s) : [node.name.to_s]
  end
end

def parts_of(root, file)
  result = Prism.parse_file(root + file)
  abort "#{file}: invalid Ruby" unless result.success?

  parts = Hash.new { |hash, (owner, name)| hash[[owner, name]] = Part.new(file, owner, name, []) }
  split = lambda do |body, owner|
    (body ? body.compact_child_nodes : []).each do |node|
      case node
      when Prism::ClassNode, Prism::ModuleNode
        inner = owner + path_of(node.constant_path)
        parts[[inner, nil]].nodes << node.superclass if node.is_a?(Prism::ClassNode) && node.superclass
        split.(node.body, inner)
      when Prism::SingletonClassNode then split.(node.body, owner)
      when Prism::DefNode, Prism::ConstantWriteNode then parts[[owner, node.name.to_s]].nodes << node
      else
        name = node.arguments&.arguments&.first if node.is_a?(Prism::CallNode) && node.name.start_with?("def_node_")
        parts[[owner, name.is_a?(Prism::SymbolNode) ? name.unescaped : nil]].nodes << node
      end
    end
  end
  split.(result.value.statements, [])
  parts.values.reject { |part| part.name == LEFT_OUT }
end

files = files_of("lib/rubocop/**/*.rb").transform_values { |paths| paths.grep_v(%r{/(?:internal_affairs|generator)}) }
twice = files.values.flatten.tally.select { |_, times| times > 1 }.keys - REPLACED
abort "in both directories: #{twice.join(", ")}" if twice.any?
BY_FILE = files.flat_map { |root, paths| paths.map { |path| [path, parts_of(root, path)] } }.to_h
shared = BY_FILE.slice(*SHARED).values.flatten
OWNERS = BY_FILE.except(*SHARED).values.flatten.group_by(&:owner).except(*NAMESPACES)
CALLED_BY_SHARED = shared.flat_map { |part| part.names.keys }.to_h { |name| [name, true] }.freeze

# The classes and modules that a name can mean there. All of them, rather than the nearest, and for `A::B` also `A`.
def owners_of(space, path)
  (0..space.size).flat_map do |depth|
    (1..path.size).map { |size| space.first(depth) + path.first(size) }.select { |owner| OWNERS.key?(owner) }
  end
end

def reached_from(file)
  found = {}
  entered = {}
  names = CALLED_BY_SHARED.dup
  waiting = Hash.new { |hash, name| hash[name] = [] }
  queue = []
  enter = lambda do |owner|
    next if entered[owner]

    entered[owner] = true
    OWNERS[owner].each do |part|
      wanted = part.name.nil? || part.name.match?(UNNAMED) || names[part.name]
      wanted ? queue << part : waiting[part.name] << part
    end
  end
  queue.concat(BY_FILE[file])
  while (part = queue.shift)
    next if found[part.id]

    found[part.id] = true
    queue.concat(BY_FILE[part.file]) if part.dynamic?
    part.names.each_key do |name|
      names[name] = true
      queue.concat(waiting.delete(name) || [])
    end
    part.constants.each_key { |path| owners_of(part.owner, path).each(&enter) }
  end
  found.keys.sort
end

cops = {}
DEPARTMENTS = ROOTS.one? ? "{bundler,gemspec,layout,lint,metrics,migration,naming,security,style}/**" : "*"
files_of("lib/rubocop/cop/#{DEPARTMENTS}/*.rb")[ROOTS.last].each do |path|
  reached = reached_from(path)
  BY_FILE[path].map(&:owner).uniq.each do |owner|
    cops[owner.last(2).join("/")] = reached if owner.size == 4 && owner.first(2) == %w[RuboCop Cop]
  end
end
digests = BY_FILE.values.flatten.to_h { |part| [part.id, part.digest] }
puts JSON.generate("prism" => Prism::VERSION, "cops" => cops, "parts" => digests.slice(*cops.values.flatten.uniq))
