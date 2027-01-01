# Records File.fnmatch? answers: ruby tests/config/fnmatch.rb > tests/config/fnmatch.tsv
srand(1)
DIRS = %w[app lib a b .github .x vendor spec é app2].freeze
FILES = %w[a.rb b.rb user.rb .pryrc .rb Gemfile foo.gemspec a_spec.rb ab é.rb [a].rb a.b.rb a}b].freeze
PARTS = ['**', '*', 'a', 'app', 'app*', '?', 'l?b', '[a-c]', '[!a]', '[^a]', '{app,lib}', '{a,b/c}', '.*', 'vendor',
         'é', 'spec', '{a', 'a}', '{}', '{a,{b,lib}}', '***', '\\*', '[a', '[]a]', '[a-]'].freeze
LAST = ['*', '**', '**/*', '*.rb', '*.{rb,gemspec}', 'a.rb', '*_spec.rb', '.*', '*.b*', '[ab].rb', '?.rb', '.pryrc',
        'Gemfile', '*e*', '', '{Gemfile,*.rb}', '[\\[]a].rb', '*a*.rb', 'é.rb', '\\[a\\].rb', '[é-ê].rb', 'a}b'].freeze
fixed = ['**/*.rb', '**/*', '**/.pryrc', '**/*Fastfile', '/app/vendor/**/*', 'app/**/*', '**/spec/**/*', '**/**/a.rb',
         '/app/{vendor/**/*,lib/**/*}', '**/', 'app/', '*']
pairs = Hash.new
paths = Array.new(400) do
  (rand < 0.4 ? '/' : '') + (Array.new(rand(4)) { DIRS.sample } + [FILES.sample]).join('/') + (rand < 0.08 ? '/' : '')
end
fixed.each { |pattern| paths.first(80).each { |path| pairs[[pattern, path]] = true } }
6000.times do
  pattern = (rand < 0.3 ? '/' : '') + (Array.new(rand(4)) { PARTS.sample } + [LAST.sample]).join('/')
  path = paths.sample
  pairs[[pattern, path]] = true
end
flags = File::FNM_PATHNAME | File::FNM_EXTGLOB
rows = pairs.keys.map do |pattern, path|
  [pattern, path, *[flags, flags | File::FNM_DOTMATCH].map { |f| File.fnmatch?(pattern, path, f) ? 1 : 0 }]
end
hits, misses = rows.partition { |row| row[2] == 1 || row[3] == 1 }
puts (hits + misses.first(1500)).map { |row| row.join("\t") }
