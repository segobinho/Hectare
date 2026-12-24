# Cria um volume NTFS em um disco virtual e o enche com os casos de teste.
#
# Só roda no GitHub Actions, em uma máquina descartável. O volume fica montado
# em `Letter`, e `Image` recebe uma cópia do disco.
param(
    [Parameter(Mandatory)] [string] $Image,
    [Parameter(Mandatory)] [string] $Letter,
    # Recebe um disco pequeno em exFAT.
    [Parameter(Mandatory)] [string] $ExfatLetter,
    # Registros de 4 KB no lugar de 1 KB.
    [switch] $Large
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Este roteiro só roda no GitHub Actions.' }
foreach ($used in $Letter, $ExfatLetter) {
    if (Test-Path "${used}:\") { throw "A unidade ${used}: já existe." }
}

$disk = "$Image.origem.vhd"
$root = "${Letter}:\"

function Invoke-Diskpart([string[]] $Commands) {
    $script = New-TemporaryFile
    Set-Content $script $Commands
    diskpart /s $script
}

# O `compact` nem sempre termina com zero. Os testes conferem o resultado.
function Invoke-Compact([string[]] $Options) {
    $PSNativeCommandUseErrorActionPreference = $false
    compact.exe /c @Options
}

function New-File([string] $Name, [byte[]] $Content) {
    [IO.File]::WriteAllBytes("$root$Name", $Content)
}

Invoke-Diskpart "create vdisk file=`"$disk`" maximum=400 type=fixed", 'attach vdisk',
    'create partition primary', "assign letter=$Letter"
$options = @("${Letter}:", '/FS:NTFS', '/Q', '/Y', '/V:Hectare')
if ($Large) { $options += '/L' }
format.com @options

# O Windows não liga a compactação WOF sozinho em um disco virtual.
function Enable-Wof {
    $PSNativeCommandUseErrorActionPreference = $false
    fltmc.exe attach wof "${Letter}:"
    fltmc.exe instances -f wof
}
Enable-Wof

$text = [Text.Encoding]::ASCII.GetBytes('abcdefgh' * 50000)
$random = [byte[]]::new(100000)
[Random]::new(1).NextBytes($random)

New-File 'comum' $random
New-File 'vazio' @()
New-File 'pequeno' ([byte[]](1..13))
New-File 'ação 🦀.txt' ([byte[]]::new(600))
New-File ('n' * 255) $random
New-File "metade solta $([char]0xD83E).txt" ([byte[]](1..5))

New-File 'compactado' $text
Invoke-Compact "${root}compactado"
New-File 'compactado sem ganho' $random
Invoke-Compact "${root}compactado sem ganho"
New-File 'wof' $text
Invoke-Compact /exe:lzx, "${root}wof"

New-File 'fluxo extra' $random
Set-Content -LiteralPath "${root}fluxo extra" -Stream 'outro' -Value ('x' * 50000)
Set-Content -LiteralPath "${root}fluxo extra" -Stream 'pequeno' -Value 'x'

# Um arquivo esparso com muitas ilhas tem uma lista de trechos enorme.
foreach ($case in @(@('esparso', 10), @('esparso com muitas ilhas', 3000), @('so buraco', 0))) {
    $path = "$root$($case[0])"
    [IO.File]::WriteAllBytes($path, @())
    fsutil sparse setflag $path | Out-Null
    $file = [IO.File]::OpenWrite($path)
    $file.SetLength(400MB)
    for ($i = 0; $i -lt $case[1]; $i++) {
        $file.Position = $i * 128KB
        $file.WriteByte(1)
    }
    $file.Dispose()
}

# Vários nomes. Com 300, eles não cabem em um só registro.
New-Item -ItemType Directory "${root}nomes" | Out-Null
New-File 'nomes\original' $random
foreach ($i in 1..300) {
    New-Item -ItemType HardLink "${root}nomes\outro nome bem comprido $i" -Target "${root}nomes\original" | Out-Null
}
New-File 'tres' ([byte[]](1))
New-Item -ItemType HardLink "${root}nomes\tres" -Target "${root}tres" | Out-Null

New-Item -ItemType Junction "${root}juncao" -Target "${root}nomes" | Out-Null
New-Item -ItemType SymbolicLink "${root}link de pasta" -Target "${root}nomes" | Out-Null
New-Item -ItemType SymbolicLink "${root}link de arquivo" -Target "${root}comum" | Out-Null

# Dois arquivos que crescem juntos, um pouco de cada vez, ficam fragmentados.
$files = foreach ($name in 'fragmentado', 'vizinho') {
    [IO.FileStream]::new("$root$name", 'Create', 'Write', 'None', 1, 'WriteThrough')
}
foreach ($i in 1..2000) {
    $block = [byte[]]::new(4096)
    [Array]::Fill($block, [byte] ($i % 251))
    foreach ($file in $files) { $file.Write($block, 0, 4096) }
}
$files | ForEach-Object Dispose

# Apaga um arquivo sim, outro não. Os novos reaproveitam os registros.
New-Item -ItemType Directory "${root}muitos" | Out-Null
$block = [byte[]]::new(8192)
foreach ($i in 1..12000) { [IO.File]::WriteAllBytes("${root}muitos\$i", $block) }
foreach ($i in 1..12000) { if ($i % 2) { [IO.File]::Delete("${root}muitos\$i") } }
New-Item -ItemType Directory "${root}reaproveitados" | Out-Null
foreach ($i in 1..2000) { [IO.File]::WriteAllText("${root}reaproveitados\novo $i", "$i") }

fsutil fsinfo ntfsinfo "${Letter}:"

# Só um disco desmontado tem tudo gravado.
Invoke-Diskpart "select vdisk file=`"$disk`"", 'detach vdisk'
Copy-Item $disk $Image
Invoke-Diskpart "select vdisk file=`"$disk`"", 'attach vdisk'
Start-Sleep 3
if (-not (Test-Path $root)) {
    Invoke-Diskpart "select vdisk file=`"$disk`"", 'select partition 1', "assign letter=$Letter"
}
Enable-Wof

Invoke-Diskpart "create vdisk file=`"$Image.exfat.vhd`" maximum=50 type=fixed", 'attach vdisk',
    'create partition primary', "assign letter=$ExfatLetter"
format.com "${ExfatLetter}:" /FS:exFAT /Q /Y /V:Outro
[IO.File]::WriteAllBytes("${ExfatLetter}:\comum", $random)

"Itens na raiz: $((Get-ChildItem $root).Count)"
