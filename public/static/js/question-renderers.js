// Question Renderers Module
// Handles rendering and validation for all question types

// Utility function to escape HTML
function escapeHtml(text) {
    const div = document.createElement('div');
    div.textContent = text;
    return div.innerHTML;
}

const QuestionRenderers = {
    render(question, container, options = {}) {
        const renderer = this.getRenderer(question.qtype);
        renderer.render(question, container, options);
    },
    
    getRenderer(qtype) {
        const renderers = {
            'SCQ': SCQRenderer,
            'MCQ': MCQRenderer,
            'TF': TFRenderer,
            'ORD': OrderingRenderer,
            'SHORT': ShortAnswerRenderer,
            'MATCH': MatchingRenderer,
            'FILL': FillBlankRenderer,
            'NUMERIC': NumericRenderer,
        };
        return renderers[qtype] || DefaultRenderer;
    },
    
    getAnswer(question, container) {
        const renderer = this.getRenderer(question.qtype);
        return renderer.getAnswer(question, container);
    },
    
    validate(question, answer) {
        const renderer = this.getRenderer(question.qtype);
        return renderer.validate(question, answer);
    },
    
    showCorrect(question, container, correctAnswer) {
        const renderer = this.getRenderer(question.qtype);
        if (renderer.showCorrect) {
            renderer.showCorrect(question, container, correctAnswer);
        }
    }
};

// Single Choice Question Renderer (existing)
const SCQRenderer = {
    render(question, container, options) {
        const choices = question.choices || [];
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="question-choices">
                ${choices.map(choice => `
                    <label class="choice">
                        <input type="radio" name="q_${question.question_id}" value="${choice.id}">
                        <span class="choice-label">${escapeHtml(choice.label)}</span>
                    </label>
                `).join('')}
            </div>
        `;
    },
    
    getAnswer(question, container) {
        const selected = container.querySelector(`input[name="q_${question.question_id}"]:checked`);
        return selected ? { choice_id: selected.value } : null;
    },
    
    validate(question, answer) {
        return answer !== null && answer.choice_id;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.scq_choice_id) {
            const correctInput = container.querySelector(`input[value="${correctAnswer.scq_choice_id}"]`);
            if (correctInput) {
                correctInput.closest('.choice').classList.add('correct-answer');
            }
        }
    }
};

// Multiple Choice Question Renderer (existing)
const MCQRenderer = {
    render(question, container, options) {
        const choices = question.choices || [];
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="question-choices">
                ${choices.map(choice => `
                    <label class="choice">
                        <input type="checkbox" name="q_${question.question_id}" value="${choice.id}">
                        <span class="choice-label">${escapeHtml(choice.label)}</span>
                    </label>
                `).join('')}
            </div>
        `;
    },
    
    getAnswer(question, container) {
        const selected = container.querySelectorAll(`input[name="q_${question.question_id}"]:checked`);
        const choice_ids = Array.from(selected).map(input => input.value);
        return choice_ids.length > 0 ? { choice_ids } : null;
    },
    
    validate(question, answer) {
        return answer !== null && answer.choice_ids && answer.choice_ids.length > 0;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.mcq_choice_ids) {
            correctAnswer.mcq_choice_ids.forEach(cid => {
                const correctInput = container.querySelector(`input[value="${cid}"]`);
                if (correctInput) {
                    correctInput.closest('.choice').classList.add('correct-answer');
                }
            });
        }
    }
};

// True/False Renderer
const TFRenderer = {
    render(question, container, options) {
        // Validate TF questions have exactly 2 choices
        if (!question.choices || question.choices.length !== 2) {
            container.innerHTML = `
                <div class="question-stem">${escapeHtml(question.stem)}</div>
                <div class="error">Question Vrai/Faux mal formée : doit avoir exactement 2 choix</div>
            `;
            return;
        }
        
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="tf-options">
                <label class="tf-option">
                    <input type="radio" name="q_${question.question_id}" value="${question.choices[0].id}">
                    <span class="tf-label">✓ Vrai</span>
                </label>
                <label class="tf-option">
                    <input type="radio" name="q_${question.question_id}" value="${question.choices[1].id}">
                    <span class="tf-label">✗ Faux</span>
                </label>
            </div>
        `;
    },
    
    getAnswer(question, container) {
        const selected = container.querySelector(`input[name="q_${question.question_id}"]:checked`);
        return selected ? { choice_id: selected.value } : null;
    },
    
    validate(question, answer) {
        return answer !== null && answer.choice_id;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.tf_choice_id) {
            const correctInput = container.querySelector(`input[value="${correctAnswer.tf_choice_id}"]`);
            if (correctInput) {
                correctInput.closest('.tf-option').classList.add('correct-answer');
            }
        }
    }
};

// Ordering Renderer (Drag & Drop)
const OrderingRenderer = {
    render(question, container, options) {
        const items = (question.choices || []).map(c => `
            <div class="ordering-item" draggable="true" data-id="${c.id}">
                <span class="drag-handle">☰</span>
                <span class="item-label">${escapeHtml(c.label)}</span>
            </div>
        `).join('');
        
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="ordering-instruction">Glissez-déposez pour ordonner les éléments</div>
            <div class="ordering-container" id="ordering_${question.question_id}">
                ${items}
            </div>
        `;
        
        this.initDragDrop(container.querySelector('.ordering-container'));
    },
    
    initDragDrop(container) {
        let draggedItem = null;
        
        container.addEventListener('dragstart', (e) => {
            draggedItem = e.target.closest('.ordering-item');
            if (draggedItem) {
                draggedItem.classList.add('dragging');
            }
        });
        
        container.addEventListener('dragend', (e) => {
            if (draggedItem) {
                draggedItem.classList.remove('dragging');
                draggedItem = null;
            }
        });
        
        container.addEventListener('dragover', (e) => {
            e.preventDefault();
            if (!draggedItem) return;
            
            const afterElement = this.getDragAfterElement(container, e.clientY);
            if (afterElement == null) {
                container.appendChild(draggedItem);
            } else {
                container.insertBefore(draggedItem, afterElement);
            }
        });
    },
    
    getDragAfterElement(container, y) {
        const draggableElements = [...container.querySelectorAll('.ordering-item:not(.dragging)')];
        return draggableElements.reduce((closest, child) => {
            const box = child.getBoundingClientRect();
            const offset = y - box.top - box.height / 2;
            if (offset < 0 && offset > closest.offset) {
                return { offset: offset, element: child };
            } else {
                return closest;
            }
        }, { offset: Number.NEGATIVE_INFINITY }).element;
    },
    
    getAnswer(question, container) {
        const items = container.querySelectorAll('.ordering-item');
        const ordered_ids = Array.from(items).map(item => item.dataset.id);
        return ordered_ids.length > 0 ? { ordered_ids } : null;
    },
    
    validate(question, answer) {
        return answer && answer.ordered_ids && answer.ordered_ids.length > 0;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.ord_ordered_ids) {
            const correctOrder = correctAnswer.ord_ordered_ids;
            const orderDiv = document.createElement('div');
            orderDiv.className = 'correct-order';
            orderDiv.innerHTML = '<strong>Ordre correct:</strong> ' + 
                correctOrder.map((id, i) => {
                    const choice = question.choices.find(c => c.id === id);
                    return `${i+1}. ${choice ? escapeHtml(choice.label) : id}`;
                }).join(', ');
            container.appendChild(orderDiv);
        }
    }
};

// Short Answer Renderer
const ShortAnswerRenderer = {
    render(question, container, options) {
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="short-answer-container">
                <input type="text" 
                       class="short-answer-input" 
                       id="short_${question.question_id}"
                       placeholder="Votre réponse..."
                       maxlength="500"
                       autocomplete="off">
                <div class="char-count"><span class="current">0</span>/500</div>
            </div>
        `;
        
        const input = container.querySelector('.short-answer-input');
        const charCount = container.querySelector('.current');
        input.addEventListener('input', () => {
            charCount.textContent = input.value.length;
        });
    },
    
    getAnswer(question, container) {
        const input = container.querySelector('.short-answer-input');
        return input && input.value ? { text: input.value } : null;
    },
    
    validate(question, answer) {
        return answer && answer.text && answer.text.trim().length > 0;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.short_accepted_answers) {
            const acceptedDiv = document.createElement('div');
            acceptedDiv.className = 'accepted-answers';
            acceptedDiv.innerHTML = '<strong>Réponses acceptées:</strong> ' + 
                correctAnswer.short_accepted_answers.map(escapeHtml).join(', ');
            container.appendChild(acceptedDiv);
        }
    }
};

// Matching Renderer
const MatchingRenderer = {
    render(question, container, options) {
        // Use explicit left_items and right_items if provided, otherwise split choices
        let leftItems, rightItems;
        if (question.left_items && question.right_items) {
            leftItems = question.left_items;
            rightItems = question.right_items;
        } else if (question.choices && question.choices.length >= 2) {
            // Split choices evenly, handling odd numbers by giving extra to right side
            const midPoint = Math.floor(question.choices.length / 2);
            leftItems = question.choices.slice(0, midPoint);
            rightItems = question.choices.slice(midPoint);
        } else {
            container.innerHTML = `
                <div class="question-stem">${escapeHtml(question.stem)}</div>
                <div class="error">Question d'appariement mal formée : besoin d'au moins 2 choix</div>
            `;
            return;
        }
        
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="matching-instruction">Associez chaque élément de gauche avec son correspondant à droite</div>
            <div class="matching-container">
                <div class="matching-left">
                    ${leftItems.map(item => `
                        <div class="match-item left-item" data-id="${item.id}">
                            ${escapeHtml(item.label)}
                            <select class="match-select" data-left-id="${item.id}">
                                <option value="">-- Choisir --</option>
                                ${rightItems.map(r => `<option value="${r.id}">${escapeHtml(r.label)}</option>`).join('')}
                            </select>
                        </div>
                    `).join('')}
                </div>
            </div>
        `;
    },
    
    getAnswer(question, container) {
        const selects = container.querySelectorAll('.match-select');
        const pairs = [];
        selects.forEach(select => {
            if (select.value) {
                pairs.push({
                    left_id: select.dataset.leftId,
                    right_id: select.value
                });
            }
        });
        return pairs.length > 0 ? { pairs } : null;
    },
    
    validate(question, answer) {
        return answer && answer.pairs && answer.pairs.length > 0;
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.match_pairs) {
            const correctDiv = document.createElement('div');
            correctDiv.className = 'correct-order';
            correctDiv.innerHTML = '<strong>Paires correctes:</strong><br>' + 
                correctAnswer.match_pairs.map(pair => {
                    const left = question.choices?.find(c => c.id === pair.left_id);
                    const right = question.choices?.find(c => c.id === pair.right_id);
                    return `${left ? escapeHtml(left.label) : pair.left_id} ↔ ${right ? escapeHtml(right.label) : pair.right_id}`;
                }).join('<br>');
            container.appendChild(correctDiv);
        }
    }
};

// Numeric Renderer
const NumericRenderer = {
    render(question, container, options) {
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="numeric-container">
                <input type="number" 
                       class="numeric-input" 
                       id="numeric_${question.question_id}"
                       step="any"
                       placeholder="Entrez un nombre...">
                ${question.unit ? `<span class="numeric-unit">${escapeHtml(question.unit)}</span>` : ''}
            </div>
        `;
    },
    
    getAnswer(question, container) {
        const input = container.querySelector('.numeric-input');
        if (!input) return null;
        const value = parseFloat(input.value);
        return !isNaN(value) ? { value: value } : null;
    },
    
    validate(question, answer) {
        return answer && typeof answer.value === 'number' && !isNaN(answer.value);
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && typeof correctAnswer.numeric_value === 'number') {
            const correctDiv = document.createElement('div');
            correctDiv.className = 'correct-numeric';
            const tolerance = correctAnswer.numeric_tolerance_type === 'Percentage' 
                ? `±${correctAnswer.numeric_tolerance}%` 
                : `±${correctAnswer.numeric_tolerance}`;
            correctDiv.innerHTML = `<strong>Réponse correcte:</strong> ${correctAnswer.numeric_value} (${tolerance})`;
            container.appendChild(correctDiv);
        }
    }
};

// Fill in the Blank Renderer
const FillBlankRenderer = {
    render(question, container, options) {
        // Replace [BLANK_1], [BLANK_2] etc with input fields
        let stemWithBlanks = question.stem;
        const blankRegex = /\[BLANK_(\d+)\]/g;
        let blankIndex = 0;
        
        stemWithBlanks = stemWithBlanks.replace(blankRegex, (match) => {
            const blankId = `blank_${question.question_id}_${blankIndex}`;
            const input = `<input type="text" class="fill-blank-input" data-blank-index="${blankIndex}" id="${blankId}" autocomplete="off">`;
            blankIndex++;
            return input;
        });
        
        container.innerHTML = `
            <div class="question-stem fill-blank-stem">${stemWithBlanks}</div>
        `;
    },
    
    getAnswer(question, container) {
        const inputs = container.querySelectorAll('.fill-blank-input');
        const blanks = Array.from(inputs).map((input, i) => ({
            blank_id: `blank_${i}`,
            value: input.value
        }));
        return blanks.length > 0 ? { blanks } : null;
    },
    
    validate(question, answer) {
        return answer && answer.blanks && answer.blanks.every(b => b.value && b.value.trim().length > 0);
    },
    
    showCorrect(question, container, correctAnswer) {
        if (correctAnswer && correctAnswer.fill_blanks) {
            correctAnswer.fill_blanks.forEach((blank, i) => {
                const input = container.querySelector(`[data-blank-index="${i}"]`);
                if (input && blank.accepted_answers) {
                    const correctSpan = document.createElement('span');
                    correctSpan.className = 'fill-correct';
                    correctSpan.textContent = ` (${blank.accepted_answers.map(escapeHtml).join(' / ')})`;
                    input.parentNode.insertBefore(correctSpan, input.nextSibling);
                }
            });
        }
    }
};

// Default Renderer for unknown types
const DefaultRenderer = {
    render(question, container, options) {
        container.innerHTML = `
            <div class="question-stem">${escapeHtml(question.stem)}</div>
            <div class="error">Type de question non supporté: ${escapeHtml(question.qtype)}</div>
        `;
    },
    
    getAnswer(question, container) {
        return null;
    },
    
    validate(question, answer) {
        return false;
    }
};

// Export for use in other modules
if (typeof module !== 'undefined' && module.exports) {
    module.exports = QuestionRenderers;
}
