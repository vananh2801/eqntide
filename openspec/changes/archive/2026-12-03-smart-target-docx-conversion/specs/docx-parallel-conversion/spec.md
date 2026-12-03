# Spec Delta

## MODIFIED Requirements

### Requirement: Deterministic parallel equation conversion within a document
The `.docx` conversion pipelines (**To Modern MathType** and **To OMML**) SHALL parallelize independent per-equation computation across available CPU cores while assembling the output package in deterministic document order.

#### Scenario: Multi-equation document produces deterministic output across parallel workers
- **WHEN** a `.docx` document containing multiple equations across `word/document.xml` and related parts is converted with parallel execution enabled
- **THEN** all convertible equations are processed, package part names (`oleObject*.bin`, `equation*.emf`/`equation*.png`) and relationship IDs (`rId*`) are assigned in deterministic document order, and the resulting document matches single-threaded semantics

#### Scenario: Per-equation error isolation is preserved under parallel execution
- **WHEN** one equation inside a `.docx` fails to decode, encode, or render while other equations succeed
- **THEN** only the failing equation is left untouched and counted in `errors`, while all other valid equations are converted and written to the output `.docx`

### Requirement: Bounded-memory chunked parallel equation processing within a document
The `.docx` conversion pipelines (**To Modern MathType** and **To OMML**) SHALL process equations inside each XML part in bounded parallel chunks rather than materializing all prepared equation binaries, previews, and rewritten XML subtrees simultaneously, while producing deterministic output identical to unchunked execution.

#### Scenario: Large multi-thousand-equation document executes in bounded chunks
- **WHEN** a `.docx` document containing thousands of equations is converted using multi-core parallelism
- **THEN** equation preparation runs in bounded chunks with completed equation payloads assembled and intermediate per-chunk buffers released before advancing to the next chunk, preserving deterministic part names, relationship IDs, and summary counts
